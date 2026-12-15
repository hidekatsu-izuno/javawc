import java.rmi.*;
import java.rmi.dgc.*;
import java.rmi.registry.*;
import java.rmi.server.*;
import java.util.LinkedHashMap;
import java.util.Map;

@SuppressWarnings({"deprecation", "removal"})
public final class RmiContractProbe implements Registry, DGC, Unreferenced {
    private final Map<String,Remote> entries = new LinkedHashMap<>();

    public void bind(String name, Remote value) throws AlreadyBoundException {
        if (entries.containsKey(name)) throw new AlreadyBoundException(name);
        entries.put(name, value);
    }
    public void rebind(String name, Remote value) { entries.put(name, value); }
    public void unbind(String name) throws NotBoundException {
        if (entries.remove(name) == null) throw new NotBoundException(name);
    }
    public Remote lookup(String name) throws NotBoundException {
        if (!entries.containsKey(name)) throw new NotBoundException(name);
        return entries.get(name);
    }
    public String[] list() { return entries.keySet().toArray(new String[0]); }

    public Lease dirty(ObjID[] ids, long sequence, Lease lease) {
        System.out.println(ids.length + "/" + sequence + "/" + lease.getValue());
        return lease;
    }
    public void clean(ObjID[] ids, long sequence, VMID id, boolean strong) {
        System.out.println(ids.length + "/" + sequence + "/" + strong);
    }
    public void unreferenced() { System.out.println("released"); }

    public static void main(String[] args) throws Exception {
        SecurityManager manager = new RMISecurityManager();
        System.out.println(manager.getClass().getSuperclass() == SecurityManager.class);
        System.out.println(manager.getThreadGroup() == Thread.currentThread().getThreadGroup());
        System.out.println(System.getSecurityManager() == null);
        RmiContractProbe target = new RmiContractProbe();
        LoaderHandler legacy = new LoaderHandler() {
            public Class<?> loadClass(String name) { return String.class; }
            public Class<?> loadClass(java.net.URL url, String name) { return Registry.class; }
            public Object getSecurityContext(ClassLoader loader) { return target; }
        };
        System.out.println((legacy.loadClass("local") == String.class) + "/"
                + (legacy.loadClass(null, "registry") == Registry.class) + "/"
                + (legacy.getSecurityContext(null) == target));
        Registry registry = target;
        RegistryHandler handler = new RegistryHandler() {
            public Registry registryStub(String host, int port) { return target; }
            public Registry registryImpl(int port) { return target; }
        };
        System.out.println(handler.registryStub("local", Registry.REGISTRY_PORT) == handler.registryImpl(0));
        registry.bind("app", registry);
        try {
            registry.bind("app", target);
        } catch (AlreadyBoundException e) {
            System.out.println(e);
        }
        registry.rebind("app", new RmiContractProbe());
        System.out.println(registry.list()[0] + "/" + (registry.lookup("app") != target));
        registry.unbind("app");
        try {
            registry.lookup("app");
        } catch (NotBoundException e) {
            System.out.println(e);
        }
        DGC dgc = target;
        ObjID[] ids = {new ObjID(2)};
        Lease lease = new Lease(new VMID(), 5000L);
        System.out.println(dgc.dirty(ids, 0x100000001L, lease) == lease);
        dgc.clean(ids, 0x100000002L, lease.getVMID(), true);
        ((Unreferenced) target).unreferenced();
        Operation op = new Operation("int get()");
        System.out.println(op.getOperation() + "/" + op);
        System.out.println(new Operation(null).getOperation() == null);
        RMIClientSocketFactory client = (host, port) -> { throw new java.io.IOException(host + "/" + port); };
        RMIServerSocketFactory server = port -> { throw new java.io.IOException("server/" + port); };
        try {
            client.createSocket("test", Registry.REGISTRY_PORT);
        } catch (java.io.IOException e) {
            System.out.println(e.getMessage());
        }
        try {
            server.createServerSocket(1234);
        } catch (java.io.IOException e) {
            System.out.println(e.getMessage());
        }
    }
}
