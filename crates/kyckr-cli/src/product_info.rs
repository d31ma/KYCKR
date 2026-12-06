use kyckr::BackendLife;
use yckr_contracts::{PRODUCT_VERSION, ProductIdentity, ProductName, ProductStatus};

pub struct ProductInfo;

impl ProductInfo {
    #[must_use]
    pub fn identity() -> ProductIdentity {
        ProductIdentity {
            name: ProductName::Kyckr,
            version: PRODUCT_VERSION.to_owned(),
            commit: None,
        }
    }

    #[must_use]
    pub fn status(life: &BackendLife) -> ProductStatus {
        let view = life.view();
        ProductStatus {
            product: ProductName::Kyckr,
            version: PRODUCT_VERSION.to_owned(),
            state: view.state,
            since_ms: u64::try_from(view.since.elapsed().as_millis()).unwrap_or(u64::MAX),
            address: life.address(),
            linked: None,
            peer_version: None,
            peer_address: None,
        }
    }
}
