import java.rmi.AlreadyBoundException;
import java.rmi.Naming;
import java.rmi.NotBoundException;
import java.rmi.registry.LocateRegistry;
import java.rmi.registry.Registry;

public class RmiExternalListProbe {
    private static final class Route extends java.rmi.server.RMISocketFactory {
        private final int actualPort;
        boolean used;

        Route(int port) { actualPort = port; }

        public java.net.ServerSocket createServerSocket(int port) {
            throw new AssertionError("client opened a listener");
        }

        public java.net.Socket createSocket(String host, int port) throws java.io.IOException {
            if (!"registry.invalid".equals(host) || port != 1234) {
                throw new AssertionError("wrong endpoint");
            }
            used = true;
            if (actualPort < 0) throw new java.net.ConnectException("factory refused");
            if (actualPort == 0) throw new java.io.IOException("factory failed");
            return new java.net.Socket("127.0.0.1", actualPort);
        }
    }

    static void factory(int port, Registry other) throws Exception {
        Route route = new Route(port);
        Registry registry = LocateRegistry.getRegistry("registry.invalid", 1234, route);
        System.out.println("lazy=" + !route.used);
        System.out.println("entries=" + registry.list().length);
        System.out.println("routed=" + route.used);
        registry.bind("routed", other);
        try {
            System.out.println("empty=" + ((Registry) registry.lookup("routed")).list().length);
            registry.rebind("routed", LocateRegistry.getRegistry("127.0.0.1", port));
            System.out.println("new=" + ((Registry) registry.lookup("routed")).list().length);
        } finally {
            registry.unbind("routed");
        }
        try {
            LocateRegistry.getRegistry("registry.invalid", 1234, new Route(0)).list();
            throw new AssertionError("factory should fail");
        } catch (java.rmi.ConnectIOException expected) {
            System.out.println(expected.getCause().getMessage());
        }
    }

    static void defaults(int port, int empty) throws Exception {
        Route fallback = new Route(port);
        java.rmi.server.RMISocketFactory.setSocketFactory(fallback);
        Registry plain = LocateRegistry.getRegistry("registry.invalid", 1234);
        System.out.println("fallback=" + plain.list().length + "/" + fallback.used);
        Registry overridden = LocateRegistry.getRegistry("registry.invalid", 1234, new Route(empty));
        System.out.println("override=" + overridden.list().length);
        try {
            LocateRegistry.getRegistry("registry.invalid", 1234, new Route(-1)).list();
            throw new AssertionError("factory should refuse");
        } catch (java.rmi.ConnectException expected) {
            System.out.println(expected.getCause().getMessage());
        }
    }

    static void report(String[] names, String prefix) {
        System.out.println(names.length);
        for (String name : names) {
            if (!name.startsWith(prefix)) throw new AssertionError();
            String key = name.substring(prefix.length());
            System.out.println(key.length() + " " + key.hashCode());
        }
    }
    public static void main(String[] args) throws Exception {
        int port = Integer.parseInt(args[0]);
        int empty = Integer.parseInt(args[1]);
        String base = "//127.0.0.1:" + port + "/";
        Registry remote = LocateRegistry.getRegistry("127.0.0.1", port);
        report(remote.list(), "");
        report(Naming.list("rmi:" + base), base);
        report(((Registry)Naming.lookup(base)).list(), "");
        Registry other = LocateRegistry.getRegistry("127.0.0.1", empty);
        report(other.list(), "");
        factory(port, other);
        Registry alias = (Registry) remote.lookup("台帳\u0000\ud83d\ude00");
        report(alias.list(), "");
        report(((Registry) Naming.lookup(base + "%65cho")).list(), "");
        for (String key : remote.list()) {
            if (key.length() > 65535) report(((Registry) remote.lookup(key)).list(), "");
        }

        String key = "再登録";
        String path = base + key;
        try {
            remote.lookup(key);
            throw new AssertionError("unexpected binding");
        } catch (NotBoundException e) {
            System.out.println("missing=" + e.getMessage());
        }
        remote.bind(key, other);
        try {
            try {
                Naming.bind(path, other);
                throw new AssertionError("duplicate binding");
            } catch (AlreadyBoundException e) {
                System.out.println("duplicate=" + e.getMessage());
            }
            report(((Registry) Naming.lookup(path)).list(), "");
            Naming.rebind(path, remote);
            System.out.println("rebound=" + ((Registry) remote.lookup(key)).list().length);
            remote.rebind(key, alias);
            report(((Registry) remote.lookup(key)).list(), "");
        } finally {
            Naming.unbind(path);
        }
        try {
            remote.unbind(key);
            throw new AssertionError("unexpected unbind");
        } catch (NotBoundException e) {
            System.out.println("removed=" + e.getMessage());
        }
        defaults(port, empty);
    }
}
