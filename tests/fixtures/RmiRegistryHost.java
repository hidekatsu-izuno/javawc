import java.rmi.registry.LocateRegistry;
import java.rmi.registry.Registry;
import java.rmi.server.ExportException;
import java.rmi.server.UnicastRemoteObject;

public class RmiRegistryHost {
    public static void main(String[] args) throws Exception {
        int port = Integer.parseInt(args[0]);
        Registry local = LocateRegistry.createRegistry(port);
        Registry child = LocateRegistry.createRegistry(0);
        try {
            local.bind("child", child);
            if (local.lookup("child") != child) throw new AssertionError();
            try { LocateRegistry.createRegistry(port); throw new AssertionError(); }
            catch (ExportException expected) {}
            System.out.println("ready");
            System.out.flush();
            if (System.in.read() != 'x') throw new AssertionError();
            local.unbind("child");
        } finally {
            UnicastRemoteObject.unexportObject(child, true);
            UnicastRemoteObject.unexportObject(local, true);
        }
        UnicastRemoteObject.unexportObject(LocateRegistry.createRegistry(port), true);
        System.out.println("closed");
    }
}
