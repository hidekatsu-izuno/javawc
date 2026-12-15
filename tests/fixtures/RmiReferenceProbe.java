import java.io.*;
import java.lang.reflect.Method;
import java.rmi.*;
import java.rmi.server.*;

@SuppressWarnings("deprecation")
public final class RmiReferenceProbe {
    private static final class Ref implements ServerRef {
        private final int id;
        Ref(int id) { this.id = id; }
        public String getClientHost() { return "localhost"; }
        public RemoteStub exportObject(Remote target, Object data) { return new Stub(this); }
        public int remoteHashCode() { return id; }
        public boolean remoteEquals(RemoteRef other) {
            return other instanceof Ref && ((Ref) other).id == id;
        }
        public String remoteToString() { return "local/" + id; }
        public String getRefClass(ObjectOutput out) { return ""; }
        public Object invoke(Remote obj, Method method, Object[] args, long hash) {
            return args[0] + "/" + hash;
        }
        public RemoteCall newCall(RemoteObject obj, Operation[] ops, int op, long hash) {
            throw new AssertionError();
        }
        public void invoke(RemoteCall call) { throw new AssertionError(); }
        public void done(RemoteCall call) { throw new AssertionError(); }
        public void readExternal(ObjectInput in) { throw new AssertionError(); }
        public void writeExternal(ObjectOutput out) { throw new AssertionError(); }
    }

    private static final class Stub extends RemoteStub {
        Stub() { super(); }
        Stub(RemoteRef ref) { super(ref); }
        boolean holds(RemoteRef expected) { return ref == expected; }
        void replace(RemoteRef next) { setRef(this, next); }
    }

    private static final class Local extends RemoteObject {}
    private static final class Server extends RemoteServer {
        Server(RemoteRef ref) { super(ref); }
    }
    private static final class Peer {
        public boolean equals(Object obj) { return obj instanceof Stub; }
    }

    public static void main(String[] args) throws Exception {
        RemoteRef first = new Ref(19);
        Server localServer = new Server(first);
        System.out.println(localServer.getRef() == first);
        System.out.println(localServer.hashCode());
        ServerRef server = (ServerRef) first;
        System.out.println(server.getClientHost() + "/" + (server.exportObject(new Local(), null).getRef() == first));
        Stub stub = new Stub(first);
        System.out.println(stub + "/" + stub.hashCode() + "/" + stub.holds(first));
        System.out.println(stub.equals(new Stub(new Ref(19))) + "/" + stub.equals(new Stub(new Ref(20))));
        System.out.println(stub.equals(new Peer()) + "/" + stub.equals(null));
        System.out.println(stub.getRef().invoke(stub, null, new Object[] {"invoke"}, 0x100000003L));
        System.out.println(RemoteObject.toStub(stub) == stub);
        Stub empty = new Stub();
        System.out.println(empty + "/" + (empty.hashCode() == System.identityHashCode(empty)));
        System.out.println(empty.equals(empty) + "/" + empty.equals(new Stub()) + "/" + stub.equals(empty));
        try {
            stub.replace(new Ref(5));
        } catch (UnsupportedOperationException e) {
            System.out.println(stub.holds(first));
        }
        for (Remote r : new Remote[] {new Local(), null}) {
            try {
                RemoteObject.toStub(r);
            } catch (NoSuchObjectException e) {
                System.out.println(e + "/" + e.getCause());
            }
        }
    }
}
