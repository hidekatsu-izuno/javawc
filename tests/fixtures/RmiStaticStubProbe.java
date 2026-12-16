import java.lang.reflect.Proxy;
import java.rmi.*;
import java.rmi.server.*;

@SuppressWarnings("deprecation")
public class RmiStaticStubProbe {
    public interface Calc extends Remote {
        int scale(int n) throws RemoteException;
    }

    public static class Base implements Calc {
        public int scale(int n) { return 2 * n; }
    }
    public static class Child extends Base {
        public int scale(int n) { return 3 * n; }
    }
    public static class Other extends Base implements Calc {}
    public static class Base_Stub extends RemoteStub implements Calc {
        public Base_Stub(RemoteRef ref) { super(ref); }
        public int scale(int n) throws RemoteException {
            try {
                Object result = ref.invoke(this, Calc.class.getMethod("scale", int.class),
                        new Object[]{n}, -1385940647286006156L);
                return (Integer) result;
            } catch (RemoteException e) {
                throw e;
            } catch (Exception e) {
                throw new UnexpectedException("unexpected", e);
            }
        }
    }

    public static class Broken extends Base implements Calc {}
    public static class Broken_Stub extends RemoteStub {
        public Broken_Stub() {}
    }
    public static class Failing extends Base implements Calc {}
    public static class Failing_Stub extends RemoteStub {
        public Failing_Stub(RemoteRef ref) {
            super(ref);
            throw new IllegalArgumentException("boom");
        }
    }
    public static class Wrong extends Base implements Calc {}
    public static class Wrong_Stub {
        public Wrong_Stub(RemoteRef ref) {}
    }

    static void check(Calc service, boolean force) throws Exception {
        Remote stub = force ? UnicastRemoteObject.exportObject(service)
                            : UnicastRemoteObject.exportObject(service, 0);
        try {
            System.out.println(Proxy.isProxyClass(stub.getClass()));
            System.out.println(stub instanceof RemoteStub);
            System.out.println(stub == RemoteObject.toStub(service));
            System.out.println(((Calc) stub).scale(7));
        } finally {
            UnicastRemoteObject.unexportObject(service, true);
        }
        try { ((Calc) stub).scale(1); }
        catch (NoSuchObjectException e) { System.out.println("revoked"); }
    }
    static void reject(Calc service, boolean force) throws Exception {
        try {
            if (force) UnicastRemoteObject.exportObject(service);
            else UnicastRemoteObject.exportObject(service, 0);
            UnicastRemoteObject.unexportObject(service, true);
            throw new AssertionError("unexpected export");
        } catch (StubNotFoundException e) {
            System.out.println(e.getCause().getClass().getName());
            if (e.getCause() instanceof java.lang.reflect.InvocationTargetException)
                System.out.println(e.getCause().getCause().getMessage());
        }
        try { RemoteObject.toStub(service); }
        catch (NoSuchObjectException e) { System.out.println("absent"); }
    }

    public static void main(String[] args) throws Exception {
        System.setProperty("java.rmi.server.ignoreStubClasses", args[0]);
        check(new Child(), false);
        System.setProperty("java.rmi.server.ignoreStubClasses", Boolean.toString(!Boolean.parseBoolean(args[0])));
        Base service = new Base();
        Remote stub = UnicastRemoteObject.exportObject(service, 0, null, null);
        try {
            System.out.println(Proxy.isProxyClass(stub.getClass()));
            System.out.println(((Calc) stub).scale(3));
        } finally {
            UnicastRemoteObject.unexportObject(service, true);
        }
        check(new Base(), true);
        check(new Other(), false);
        reject(new Other(), true);
        if (args[0].equals("false")) {
            reject(new Broken(), false);
            reject(new Failing(), false);
            reject(new Wrong(), false);
        }
    }
}
