use super::client_address::ClientAddress;
use super::group_door::GroupDoor;
use super::listener_group::ListenerGroup;
use super::listener_groups::ListenerGroups;
use super::{Dispatch, DispatchRoute, LingeringListener, ServerListener};
use crate::Failure;
use axum::Router;
use axum::serve::ListenerExt;
use std::future::IntoFuture;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use yckr_core::safety::TrustedProxies;

#[derive(Default)]
pub(in crate::server) struct GroupListeners {
    bound: Vec<(String, TcpListener, Router)>,
}

impl GroupListeners {
    pub(in crate::server) async fn bind(
        groups: &ListenerGroups,
        routes: &[DispatchRoute],
        dispatch: &Dispatch,
        proxies: &TrustedProxies,
    ) -> Result<Self, Failure> {
        let bound = Self::bind_all(&groups.groups, routes, dispatch, proxies).await?;
        Ok(Self { bound })
    }

    async fn bind_all(
        groups: &[ListenerGroup],
        routes: &[DispatchRoute],
        dispatch: &Dispatch,
        proxies: &TrustedProxies,
    ) -> Result<Vec<(String, TcpListener, Router)>, Failure> {
        let mut bound = Vec::new();
        for group in groups {
            bound.push(Self::bind_one(group, routes, dispatch, proxies).await?);
        }
        Ok(bound)
    }

    async fn bind_one(
        group: &ListenerGroup,
        routes: &[DispatchRoute],
        dispatch: &Dispatch,
        proxies: &TrustedProxies,
    ) -> Result<(String, TcpListener, Router), Failure> {
        let name = group.server_name();
        let (listener, address) = ServerListener::bind(group.host, group.port, &name).await?;
        let mut state = dispatch.clone();
        state.routes = Arc::new(ListenerGroups::group_routes(group, routes));
        let door = Arc::new(GroupDoor {
            hosts: group.hosts.clone(),
            address: ClientAddress::new(proxies.clone()),
        });
        let group_router = state.into_group_router(door, Arc::new(group.origins.clone()));
        Ok((
            format!("{name} on http://{address}"),
            listener,
            group_router,
        ))
    }

    pub(in crate::server) fn ready_lines(&self) -> Vec<String> {
        self.bound.iter().map(|(line, _, _)| line.clone()).collect()
    }

    pub(in crate::server) fn serve(self, cancellation: &CancellationToken) -> Vec<JoinHandle<()>> {
        self.bound
            .into_iter()
            .map(|(_, listener, router)| Self::serve_one(listener, router, cancellation.clone()))
            .collect()
    }

    fn serve_one(
        listener: TcpListener,
        router: Router,
        cancellation: CancellationToken,
    ) -> JoinHandle<()> {
        let served = axum::serve(
            LingeringListener::new(listener).tap_io(|_stream| {}),
            router.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .with_graceful_shutdown(async move {
            cancellation.cancelled().await;
        })
        .into_future();
        tokio::spawn(async move {
            let _ = served.await;
        })
    }
}
