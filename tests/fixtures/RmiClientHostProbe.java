import java.io.*;
import java.rmi.*;
import java.rmi.server.*;

public class RmiClientHostProbe {
    static String host() {
        try {
            return RemoteServer.getClientHost();
        } catch (ServerNotActiveException e) {
            return "inactive";
        }
    }

    public static class Payload implements Serializable {
        String trace = "";
        private void writeObject(ObjectOutputStream out) throws IOException {
            trace += " write=" + host();
            out.defaultWriteObject();
        }
        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            in.defaultReadObject();
            trace += " read=" + host();
        }
    }
    public interface Echo extends Remote {
        String who() throws RemoteException;
        void fail() throws RemoteException;
        Payload roundTrip(Payload value, Echo callback) throws RemoteException;
    }
    public static class Service implements Echo {
        public String who() { return host(); }
        public void fail() { throw new IllegalArgumentException(host()); }
        public Payload roundTrip(Payload value, Echo callback) throws RemoteException {
            value.trace += " before=" + host() + " callback=" + callback.who();
            try {
                callback.fail();
                throw new AssertionError();
            } catch (IllegalArgumentException ex) {
                value.trace += " error=" + ex.getMessage() + " after=" + host();
            }
            String[] child = new String[1];
            Thread t = new Thread(() -> child[0] = host());
            t.start();
            try {
                t.join();
            } catch (InterruptedException e) {
                throw new RemoteException("join", e);
            }
            value.trace += " child=" + child[0] + " parent=" + host();
            return value;
        }
    }
    public static void main(String[] args) throws Exception {
        Service first = new Service(), second = new Service();
        Echo a = (Echo) UnicastRemoteObject.exportObject(first, 0);
        Echo b = (Echo) UnicastRemoteObject.exportObject(second, 0);
        try {
            System.out.println(host() + " " + a.who() + " " + host());
            System.out.println(a.roundTrip(new Payload(), b).trace);
            System.out.println(host());
            try {
                a.fail();
                throw new AssertionError();
            } catch (IllegalArgumentException ex) {
                System.out.println(ex.getMessage() + " " + host());
            }
        } finally {
            UnicastRemoteObject.unexportObject(second, true);
            UnicastRemoteObject.unexportObject(first, true);
        }
    }
}
