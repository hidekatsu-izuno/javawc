import java.io.*;
import java.lang.reflect.*;
import java.rmi.*;
import java.rmi.server.*;

@SuppressWarnings("deprecation")
public final class RmiInvocationProbe {
    private static final class Ref implements RemoteRef {
        private final int id;
        Ref(int id) { this.id = id; }
        public int remoteHashCode() { return id; }
        public boolean remoteEquals(RemoteRef other) {
            return other instanceof Ref && ((Ref) other).id == id;
        }
        public String remoteToString() { return "local/" + id; }
        public String getRefClass(ObjectOutput out) { return ""; }
        public Object invoke(Remote obj, Method method, Object[] args, long hash) throws Exception {
            System.out.println(method.getName() + "/" + hash + "/" + (obj instanceof Service));
            if (failure != null) throw failure;
            return args == null ? "none" : args[0];
        }
        public RemoteCall newCall(RemoteObject obj, Operation[] ops, int op, long hash) {
            throw new AssertionError();
        }
        public void invoke(RemoteCall call) { throw new AssertionError(); }
        public void done(RemoteCall call) { throw new AssertionError(); }
        public void readExternal(ObjectInput in) { throw new AssertionError(); }
        public void writeExternal(ObjectOutput out) { throw new AssertionError(); }
    }

    public interface Service extends Remote {
        String echo() throws RemoteException;
        String echo(String arg) throws RemoteException;
        int 変換(int arg, String[][] names) throws IOException;
    }

    public interface Narrow extends Remote {
        int 変換(int arg, String[][] names) throws RemoteException;
    }

    private static Exception failure;

    private static Service proxy(RemoteObjectInvocationHandler handler) {
        return (Service) Proxy.newProxyInstance(Service.class.getClassLoader(),
                new Class<?>[]{Remote.class, Service.class}, handler);
    }

    public static void main(String[] args) throws Throwable {
        try {
            new RemoteObjectInvocationHandler(null);
        } catch (NullPointerException expected) {
            System.out.println("null ref");
        }
        RemoteObjectInvocationHandler h = new RemoteObjectInvocationHandler(new Ref(31));
        Service s = proxy(h);
        System.out.println(s);
        System.out.println(s.hashCode());
        System.out.println(s.equals(s));
        System.out.println(s.equals(proxy(new RemoteObjectInvocationHandler(new Ref(31)))));
        System.out.println(s.equals(proxy(new RemoteObjectInvocationHandler(new Ref(32)))));
        System.out.println(s.equals(null));
        System.out.println(s.equals(h));
        System.out.println(RemoteObject.toStub(s) == s);
        System.out.println(s.echo());
        System.out.println(s.echo("hello"));
        System.out.println(s.変換(75, null));
        failure = new IOException("checked");
        try {
            s.変換(0, null);
        } catch (IOException e) {
            System.out.println(e == failure);
        }
        try {
            s.echo();
        } catch (UnexpectedException e) {
            System.out.println(e.getCause() == failure);
        }
        // The proxy can only throw checked exceptions allowed by both interfaces.
        Service both = (Service) Proxy.newProxyInstance(Service.class.getClassLoader(),
                new Class<?>[]{Service.class, Narrow.class}, h);
        try {
            both.変換(0, null);
        } catch (UnexpectedException e) {
            System.out.println(e.getCause() == failure);
        }
        failure = new RemoteException();
        try {
            both.変換(0, null);
        } catch (RemoteException e) {
            System.out.println(e == failure);
        }
        failure = new IllegalStateException();
        try {
            s.echo();
        } catch (IllegalStateException e) {
            System.out.println(e == failure);
        }
        try {
            h.invoke(new Object(), null, null);
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
        try {
            h.invoke(proxy(new RemoteObjectInvocationHandler(new Ref(31))), null, null);
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
    }
}
