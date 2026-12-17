import java.rmi.registry.LocateRegistry;
import java.rmi.registry.Registry;
import java.rmi.server.UnicastRemoteObject;

public class RmiRegistryHost {
    public static void main(String[] args) throws Exception {
        int port = Integer.parseInt(args[0]);
        Registry original = LocateRegistry.createRegistry(port);
        UnicastRemoteObject.unexportObject(original, true);
        Registry root = LocateRegistry.createRegistry(port);
        Registry child = LocateRegistry.createRegistry(0);
        try {
            try {
                LocateRegistry.createRegistry(port);
                throw new AssertionError("duplicate export");
            } catch (java.rmi.server.ExportException expected) {
                System.out.println("duplicate");
            }
            child.bind("parent", root);
            root.bind("old", child);
            root.unbind("old");
            root.bind("台帳\u0000\ud83d\ude00", root);
            root.rebind("台帳\u0000\ud83d\ude00", child);
            root.bind("ready", root);
            System.out.println("ready");
            for (int i = 0; i < 200 && root.list().length != 3; i++) Thread.sleep(50);
            // Wait for the last bind even when an earlier transient size was three.
            Registry fromClient = null;
            for (int i = 0; i < 200 && fromClient == null; i++) {
                try {
                    fromClient = (Registry) root.lookup("done");
                } catch (java.rmi.NotBoundException pending) {
                    Thread.sleep(50);
                }
            }
            if (fromClient == null) throw new AssertionError("missing external bind");
            System.out.println("child=" + fromClient.list().length);
            System.out.println("root=" + ((Registry) root.lookup("台帳\u0000\ud83d\ude00")).list().length);
            try {
                root.lookup("ready");
                throw new AssertionError("external unbind");
            } catch (java.rmi.NotBoundException expected) {
                System.out.println("external removal");
            }
            try {
                root.bind("done", root);
                throw new AssertionError("duplicate local bind");
            } catch (java.rmi.AlreadyBoundException expected) {
                System.out.println("local duplicate");
            }
            root.unbind("secure");
            System.out.println("remaining=" + root.list().length);
        } finally {
            UnicastRemoteObject.unexportObject(child, true);
            UnicastRemoteObject.unexportObject(root, true);
        }
        System.out.println("closed");
    }
}
