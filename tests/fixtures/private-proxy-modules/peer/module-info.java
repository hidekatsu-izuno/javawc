module proxy.peer {
    exports proxy.peer.api;
    exports proxy.peer.limited to proxy.owner;
}
