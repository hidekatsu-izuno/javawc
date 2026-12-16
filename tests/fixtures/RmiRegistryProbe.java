import java.rmi.*;
import java.rmi.registry.*;
import java.rmi.server.*;

public class RmiRegistryProbe {
    public interface Echo extends Remote { String echo() throws RemoteException; }
    static class Service implements Echo {
        private final String value;
        Service(String value) { this.value = value; }
        public String echo() { return value; }
    }
    public static void main(String[] args) throws Exception {
        int port = Integer.parseInt(args[0]);
        String base = "rmi://127.0.0.1:" + port + "/";
        Registry handle = LocateRegistry.getRegistry("127.0.0.1", port);
        Registry server = LocateRegistry.createRegistry(port);
        Service one = new Service("one");
        Service two = new Service("two");
        try {
            Remote a = UnicastRemoteObject.exportObject(one, 0);
            Remote b = UnicastRemoteObject.exportObject(two, 0);
            server.bind("echo", one);
            System.out.println(server.lookup("echo") == one);
            System.out.println(java.lang.reflect.Proxy.isProxyClass(handle.lookup("echo").getClass()));
            System.out.println(handle.lookup("echo").equals(a));
            System.out.println(((Echo)handle.lookup("echo")).echo());
            try { handle.bind("echo", b); } catch (AlreadyBoundException ok) { System.out.println("duplicate"); }
            System.out.println(((Registry)RemoteObject.toStub(server)).list().length);
            System.out.println(Naming.list(base)[0].equals("//127.0.0.1:" + port + "/echo"));
            Naming.rebind(base + "echo", two);
            System.out.println(java.lang.reflect.Proxy.isProxyClass(server.lookup("echo").getClass()));
            System.out.println(server.lookup("echo").equals(b));
            System.out.println(((Echo)Naming.lookup(base + "%65cho")).echo());
            Naming.unbind(base + "echo");
            try { server.lookup("echo"); } catch (NotBoundException ok) { System.out.println("missing"); }
            try { Naming.list("http://localhost/"); } catch (java.net.MalformedURLException ok) { System.out.println("url"); }
            System.out.println(handle.list().length);
        } finally {
            UnicastRemoteObject.unexportObject(one, true);
            UnicastRemoteObject.unexportObject(two, true);
            System.out.println(UnicastRemoteObject.unexportObject(server, true));
        }
    }
}
