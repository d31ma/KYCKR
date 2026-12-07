<?php
#[Configuration]
#[Profile("test","development")]
#[ConditionalOnProperty({"name":"catalog.enabled","havingValue":"true","matchIfMissing":false})]
class AdaptersConfiguration {
    public static function configure($execution) {
        $cache = ['get' => [BackendDelegate::class, 'get'], 'set' => [BackendDelegate::class, 'set'], 'delete' => [BackendDelegate::class, 'delete']];
        $adapters = [
            'caches' => ['catalog' => $cache],
            'http' => ['api' => ['exchange' => [BackendDelegate::class, 'exchange']]],
            'entities' => ['data' => ['execute' => [BackendDelegate::class, 'execute']]],
            'authorize' => [BackendDelegate::class, 'authorize'],
            'authorizeEntity' => [BackendDelegate::class, 'authorizeEntity'],
        ];
        return $adapters;
    }
}

