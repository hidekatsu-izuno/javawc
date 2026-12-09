package java.net;

public final class NetworkInterfacesProbe {
    public static int inspectFixture() throws SocketException {
        NetworkInterface[] roots = NetworkInterface.read();
        if (roots.length != 1) return 1;
        NetworkInterface root = roots[0];
        if (!root.name().equals("test") || !root.displayName().equals("試験")
                || root.index() != 7 || root.isVirtual()) return 2;
        NetworkInterface[] children = root.children();
        if (children.length != 1 || children[0].parent() != root
                || !children[0].name().equals("test:1") || !children[0].isVirtual()) return 3;
        InterfaceAddress[] bindings = root.bindings();
        if (bindings.length != 2 || bindings[0].prefix() != 24 || bindings[0].broadcast() == null
                || bindings[0].broadcast().bytes()[3] != (byte) 255) return 4;
        Inet6Address address = (Inet6Address) bindings[1].address();
        if (bindings[1].prefix() != 64 || address.scope() != 7 || address.scopeInterface() != root
                || address.bytes()[0] != (byte) 254) return 5;
        if (NetworkInterface.byName("test").index() != 7
                || NetworkInterface.byIndex(7).children().length != 1
                || NetworkInterface.byName("tes") != null
                || NetworkInterface.byName("test:missing") != null
                || NetworkInterface.byIndex(0) != null
                || NetworkInterface.byIndex(8) != null) return 6;
        NetworkInterface alias = NetworkInterface.byName("test:1");
        if (alias == null || !alias.isVirtual() || alias.parent() != null
                || !alias.displayName().equals("test:1")) return 7;
        InetAddress ipv4 = bindings[0].address();
        if (!NetworkInterface.isBound(ipv4)
                || !NetworkInterface.byAddress(ipv4).name().equals("test")) return 8;
        Inet6Address unscoped = new Inet6Address(null, address.bytes(), 0);
        Inet6Address wrongScope = new Inet6Address(null, address.bytes(), 8);
        if (!NetworkInterface.isBound(address)
                || !NetworkInterface.isBound(unscoped)
                || NetworkInterface.isBound(wrongScope)
                || NetworkInterface.byAddress(wrongScope) != null) return 9;
        if (!NetworkInterface.byAddress(address).name().equals("test")) return 10;
        if (!root.isUp() || root.isLoopback() || root.isPointToPoint()
                || !root.supportsMulticast() || root.mtu() != 1500) return 11;
        byte[] hardware = root.hardwareAddress();
        if (hardware == null || hardware.length != 9 || hardware[0] != 2 || hardware[8] != 42) return 12;
        try {
            NetworkInterface.mtuOf("missing", 7);
            return 13;
        } catch (SocketException expected) {}
        return 42;
    }

    public static int inspectLoopback() throws SocketException {
        NetworkInterface[] roots = NetworkInterface.read();
        for (NetworkInterface root : roots) {
            if (root.index() <= 0 || root.name().isEmpty()) continue;
            for (InterfaceAddress binding : root.bindings()) {
                byte[] address = binding.address().bytes();
                if (address.length == 4 && address[0] == 127 && address[3] == 1
                        && binding.prefix() > 0) {
                    if (NetworkInterface.byName(root.name()).index() != root.index()
                            || !NetworkInterface.byIndex(root.index()).name().equals(root.name())
                            || !NetworkInterface.byAddress(binding.address()).name().equals(root.name())
                            || !NetworkInterface.isBound(binding.address())
                            || !root.isUp() || !root.isLoopback() || root.mtu() <= 0) return -2;
                    return 42;
                }
            }
        }
        return -1;
    }

    public static int inspectWindowsMatching() throws SocketException {
        NetworkInterface root = NetworkInterface.byIndex(7);
        Inet6Address address = (Inet6Address) root.bindings()[1].address();
        Inet6Address unscoped = new Inet6Address(null, address.bytes(), 0);
        if (NetworkInterface.isBound(unscoped) || !NetworkInterface.isBound(address)) return 1;
        Inet4Address mapped = new Inet4Address(null, new byte[] {(byte) 192, 0, 2, 24});
        NetworkInterface match = NetworkInterface.byAddress(mapped);
        if (match == null || match.index() != 7 || !NetworkInterface.isBound(mapped)) return 2;
        return 42;
    }
}

final class NetworkInterface {
    private String name;
    private String displayName;
    private int index;
    private InetAddress[] addrs;
    private InterfaceAddress[] bindings;
    private NetworkInterface[] childs;
    private NetworkInterface parent;
    private boolean virtual;

    static { init(); }

    NetworkInterface(String name, int index, InetAddress[] addrs) {
        this.name = name;
        this.index = index;
        this.addrs = addrs;
    }

    static NetworkInterface[] read() throws SocketException { return getAll(); }
    static NetworkInterface byName(String name) throws SocketException { return getByName0(name); }
    static NetworkInterface byIndex(int index) throws SocketException { return getByIndex0(index); }
    static NetworkInterface byAddress(InetAddress address) throws SocketException { return getByInetAddress0(address); }
    static boolean isBound(InetAddress address) throws SocketException { return boundInetAddress0(address); }
    String name() { return name; }
    String displayName() { return displayName; }
    int index() { return index; }
    NetworkInterface[] children() { return childs; }
    NetworkInterface parent() { return parent; }
    boolean isVirtual() { return virtual; }
    InterfaceAddress[] bindings() { return bindings; }
    boolean isUp() throws SocketException { return isUp0(name, index); }
    boolean isLoopback() throws SocketException { return isLoopback0(name, index); }
    boolean isPointToPoint() throws SocketException { return isP2P0(name, index); }
    boolean supportsMulticast() throws SocketException { return supportsMulticast0(name, index); }
    int mtu() throws SocketException { return getMTU0(name, index); }
    static int mtuOf(String name, int index) throws SocketException { return getMTU0(name, index); }
    byte[] hardwareAddress() throws SocketException { return getMacAddr0(null, name, index); }

    private static native NetworkInterface[] getAll() throws SocketException;
    private static native NetworkInterface getByName0(String name) throws SocketException;
    private static native NetworkInterface getByIndex0(int index) throws SocketException;
    private static native NetworkInterface getByInetAddress0(InetAddress address) throws SocketException;
    private static native boolean boundInetAddress0(InetAddress address) throws SocketException;
    private static native boolean isUp0(String name, int index) throws SocketException;
    private static native boolean isLoopback0(String name, int index) throws SocketException;
    private static native boolean isP2P0(String name, int index) throws SocketException;
    private static native boolean supportsMulticast0(String name, int index) throws SocketException;
    private static native int getMTU0(String name, int index) throws SocketException;
    private static native byte[] getMacAddr0(byte[] address, String name, int index) throws SocketException;
    private static native void init();
}

final class InterfaceAddress {
    private InetAddress address;
    private Inet4Address broadcast;
    private short maskLength;

    private InterfaceAddress() {}

    InetAddress address() { return address; }
    Inet4Address broadcast() { return broadcast; }
    short prefix() { return maskLength; }
}

class InetAddress {
    final byte[] value;
    InetAddress(byte[] address) { value = address; }
    byte[] bytes() { return value; }
    byte[] getAddress() { return value; }
}

final class Inet4Address extends InetAddress {
    Inet4Address(String hostname, byte[] address) { super(address); }
}

final class Inet6Address extends InetAddress {
    static class Holder {
        NetworkInterface scope_ifname;
    }

    final Holder holder6 = new Holder();
    final int scope;

    Inet6Address(String hostname, byte[] address, int scope) {
        super(address);
        this.scope = scope;
    }

    int scope() { return scope; }
    int getScopeId() { return scope < 0 ? 0 : scope; }
    NetworkInterface scopeInterface() { return holder6.scope_ifname; }
}

class SocketException extends Exception {
    SocketException(String message) { super(message); }
}
