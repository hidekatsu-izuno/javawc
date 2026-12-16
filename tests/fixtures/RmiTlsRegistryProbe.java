import java.rmi.Naming;
import java.rmi.registry.LocateRegistry;
import java.rmi.registry.Registry;
import javax.net.ssl.SSLContext;
import javax.rmi.ssl.SslRMIClientSocketFactory;

public class RmiTlsRegistryProbe {
    public interface Calc extends java.rmi.Remote {
        int add(int a, int b) throws java.rmi.RemoteException;
        Calc echo(Calc value) throws java.rmi.RemoteException;
    }

    public static void main(String[] args) throws Exception {
        SSLContext.setDefault(SslRmiHandshakeProbe.context("client", false));
        System.setProperty("javax.rmi.ssl.client.enabledProtocols", args[1]);
        Registry registry = LocateRegistry.getRegistry("127.0.0.1", Integer.parseInt(args[0]),
                                                       new SslRMIClientSocketFactory());
        System.out.println(registry.list().length);
        Registry directory = LocateRegistry.getRegistry("127.0.0.1", Integer.parseInt(args[2]));
        Registry secure = (Registry) directory.lookup("secure");
        System.out.println("secure=" + secure.list().length);
        String alias = "//127.0.0.1:" + args[2] + "/alias";
        // Supply a client-created TLS handle, then change the same binding
        // between a plain registry and a TLS handle obtained by lookup.
        Naming.bind(alias, registry);
        try {
            Registry first = (Registry) directory.lookup("alias");
            System.out.println("tls=" + ((Calc) first.lookup("calc")).add(7, 19));
            directory.rebind("alias", directory);
            Registry plain = (Registry) Naming.lookup(alias);
            System.out.println("plain=" + plain.list().length);
            Naming.rebind(alias, secure);
            Registry restored = (Registry) directory.lookup("alias");
            System.out.println("restored=" + restored.list().length);
        } finally {
            directory.unbind("alias");
        }
        Calc discovered = (Calc) directory.lookup("calc");
        System.out.println("discovered=" + discovered.add(5, 6));
        Registry other = LocateRegistry.getRegistry("127.0.0.1", 1099);
        registry.bind("transport", other);
        try {
            System.out.println(registry.list().length);
            System.out.println(registry.lookup("transport") instanceof Registry);
            registry.rebind("transport", secure);
            Registry nested = (Registry) registry.lookup("transport");
            Calc calc = (Calc) nested.lookup("calc");
            System.out.println("same=" + discovered.equals(calc));
            System.out.println("add=" + calc.add(20, 22));
            Calc returned = calc.echo(calc);
            System.out.println("echo=" + returned.equals(calc) + "/" + returned.add(4, -1));
            registry.rebind("transport", returned);
            Calc copy = (Calc) registry.lookup("transport");
            System.out.println("copy=" + copy.equals(calc) + "/" + copy.add(-1, 9));
        } finally {
            registry.unbind("transport");
        }
        System.out.println(registry.list().length);
    }
}
