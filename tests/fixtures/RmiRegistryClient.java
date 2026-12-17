import java.rmi.NotBoundException;
import java.rmi.registry.LocateRegistry;
import java.rmi.registry.Registry;
import java.util.Arrays;

public class RmiRegistryClient {
    public static void main(String[] args) throws Exception {
        Registry registry = LocateRegistry.getRegistry("127.0.0.1", Integer.parseInt(args[0]));
        String[] keys = registry.list();
        Arrays.sort(keys);
        if (!Arrays.equals(keys, new String[]{"ready", "台帳\u0000\ud83d\ude00"}))
            throw new AssertionError(Arrays.toString(keys));
        Registry child = (Registry) registry.lookup(keys[1]);
        if (!Arrays.equals(child.list(), new String[]{"parent"})) throw new AssertionError("child");
        Registry parent = (Registry) child.lookup("parent");
        System.out.println("parent=" + parent.list().length);
        try {
            registry.lookup("old");
            throw new AssertionError("removed name");
        } catch (NotBoundException expected) {
            System.out.println("missing=" + expected.getMessage());
        }
        String key = "alias\u0000台帳";
        registry.bind(key, child);
        try {
            registry.bind(key, parent);
            throw new AssertionError("duplicate");
        } catch (java.rmi.AlreadyBoundException expected) {
            if (!key.equals(expected.getMessage())) throw new AssertionError("duplicate message");
            System.out.println("duplicate");
        }
        System.out.println("bound=" + ((Registry) registry.lookup(key)).list().length);
        registry.rebind(key, parent);
        System.out.println("replaced=" + ((Registry) registry.lookup(key)).list().length);
        registry.unbind(key);
        try {
            registry.unbind(key);
            throw new AssertionError("double removal");
        } catch (NotBoundException expected) {
            System.out.println("removed");
        }
        registry.unbind("ready");
        registry.rebind(keys[1], parent);
        registry.bind("secure", LocateRegistry.getRegistry("127.0.0.1", 1099,
                new javax.rmi.ssl.SslRMIClientSocketFactory()));
        System.out.println("tls=" + registry.lookup("secure").equals(
                LocateRegistry.getRegistry("127.0.0.1", 1099, new javax.rmi.ssl.SslRMIClientSocketFactory())));
        System.out.println("again=" + registry.list().length);
        registry.bind("done", child);
    }
}
