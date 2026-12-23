package org.javawc.management;

import java.io.*;
import java.net.*;
import java.rmi.*;
import java.rmi.dgc.*;
import java.rmi.server.*;
import java.security.SecureRandom;
import java.util.*;
import javax.management.*;
import javax.management.remote.*;
import javax.security.auth.Subject;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLServerSocket;

/**
 * Optional JRMP endpoint for a local MBeanServerConnection. The application
 * owns the accept loop and supplies the access policy. The standard runtime
 * registry is never exported. Supply an SSLContext for mutual TLS.
 */
public final class RemoteJmxServer implements AutoCloseable {
    private final ServerSocket listener;
    private final String host;
    private final JMXAuthenticator authenticator;
    private final MBeanServerConnection beans;
    private final SecureRandom random = new SecureRandom();
    private final Map<Long, String> clients = Collections.synchronizedMap(new HashMap<>());
    private final List<Socket> peers = new ArrayList<>();
    private final long server;
    private volatile boolean closed;

    public RemoteJmxServer(InetAddress address, int port, MBeanServerConnection beans,
                           JMXAuthenticator authenticator) throws IOException {
        this(address, port, beans, authenticator, null);
    }

    /** A configured context protects both registry and JMX calls with mutual TLS. */
    public RemoteJmxServer(InetAddress address, int port, MBeanServerConnection beans,
                           JMXAuthenticator authenticator, SSLContext context) throws IOException {
        if (address.isAnyLocalAddress()) throw new IllegalArgumentException("Specify a concrete address");
        this.host = address.getHostAddress();
        this.beans = Objects.requireNonNull(beans);
        this.authenticator = Objects.requireNonNull(authenticator);
        this.server = nextId();
        if (context == null) {
            this.listener = new ServerSocket(port, 32, address);
        } else {
            SSLServerSocket tls = (SSLServerSocket) context.getServerSocketFactory()
                    .createServerSocket(port, 32, address);
            try {
                tls.setNeedClientAuth(true);
                this.listener = tls;
            } catch (RuntimeException ex) {
                tls.close();
                throw ex;
            }
        }
    }

    public int getPort() { return listener.getLocalPort(); }

    private long nextId() {
        long id;
        do { id = random.nextLong(); } while (id >= 0 && id <= 2 || id == server || clients.containsKey(id));
        return id;
    }

    /** Run on an application-owned thread. Closing the listener ends the loop. */
    public void serve() throws IOException {
        while (!closed) serveOnce();
    }

    /** Process one round of JRMP calls, including reused connections.
     * Only one thread may run the accept loop. */
    public void serveOnce() throws IOException {
        Socket socket = null;
        try {
            listener.setSoTimeout(peers.isEmpty() ? 0 : 20);
            socket = listener.accept();
        } catch (SocketTimeoutException idle) {
            // A persistent connection can have another call waiting.
        } catch (SocketException ex) {
            if (closed) return;
            throw ex;
        }
        if (socket != null) {
            synchronized (peers) {
                if (closed || peers.size() >= 32) socket.close();
                else peers.add(socket);
            }
        }
        for (int i = peers.size() - 1; i >= 0; i--) {
            Socket peer = peers.get(i);
            try {
                if (Jrmp.exchange(this, peer, peer == socket)) continue;
            } catch (IOException ex) {
                // Disconnect, incomplete frame or failed TLS handshake.
            }
            synchronized (peers) { peers.remove(i); }
            peer.close();
        }
        Thread.yield();
    }

    public void close() throws IOException {
        closed = true;
        listener.close();
        synchronized (peers) {
            for (Socket peer : peers) peer.close();
        }
        clients.clear();
    }

    private Jrmp.Stub stub(long id) {
        return new Jrmp.Stub(host, getPort(), id, id == server, listener instanceof SSLServerSocket);
    }

    Object dispatch(ObjectInputStream in) throws Exception {
        long id = in.readLong();
        if (!UID.read(in).equals(new UID((short)0))) throw new NoSuchObjectException("Unknown object");
        int op = in.readInt();
        long method = in.readLong();
        if (id == ObjID.REGISTRY_ID && method == 4905912898345647071L) {
            if (op == 1) return new String[]{"jmxrmi"};
            if (op != 2) throw new AccessException("Read-only registry");
            if (!"jmxrmi".equals(in.readObject())) throw new NotBoundException();
            return stub(server);
        }
        if (id == ObjID.DGC_ID && method == -669196253586618813L) {
            ObjID[] targets = (ObjID[])in.readObject();
            in.readLong();
            if (op == 1) {
                Lease lease = (Lease)in.readObject();
                return new Lease(lease.getVMID() == null ? new VMID() : lease.getVMID(), 600000);
            }
            if (op == 0) {
                in.readObject();
                in.readBoolean();
                return Jrmp.VOID;
            }
        }
        if (op != -1) throw new UnmarshalException("Unknown JRMP operation");
        if (id == server) {
            if (method == -8081107751519807347L) return "1.0";
            if (method != -1089742558549201240L) throw new UnmarshalException("Unknown RMIServer method");
            Object credentials = in.readObject();
            Subject subject = authenticator.authenticate(credentials);
            if (subject == null) throw new SecurityException("Authentication failed");
            synchronized (clients) {
                if (closed) throw new IOException("Server closed");
                long client = nextId();
                clients.put(client, "rmi:  " + Long.toUnsignedString(client));
                return stub(client);
            }
        }
        String client = clients.get(id);
        if (client == null) throw new NoSuchObjectException("No such connection");
        if (method == -67907180346059933L) return client;
        if (method == -4742752445160157748L) {
            clients.remove(id);
            return Jrmp.VOID;
        }
        if (method == 6047668923998658472L) { noSubject(in); return beans.getDefaultDomain(); }
        if (method == -6662314179953625551L) { noSubject(in); return beans.getDomains(); }
        if (method == -2042362057335820635L) { noSubject(in); return beans.getMBeanCount(); }
        ObjectName name = (ObjectName) in.readObject();
        if (method == -1089783104982388203L) {
            String attribute = (String) in.readObject();
            noSubject(in);
            return beans.getAttribute(name, attribute);
        }
        if (method == 6285293806596348999L) {
            String[] attributes = (String[]) in.readObject();
            noSubject(in);
            return beans.getAttributes(name, attributes);
        }
        if (method == 8325683335228268564L) { noSubject(in); return Jrmp.primitive(beans.isRegistered(name)); }
        if (method == -7404813916326233354L) { noSubject(in); return beans.getMBeanInfo(name); }
        if (method == 6950095694996159938L) { noSubject(in); return beans.getObjectInstance(name); }
        if (method == -2147516868461740814L) {
            String type = (String)in.readObject();
            noSubject(in);
            return Jrmp.primitive(beans.isInstanceOf(name, type));
        }
        if (method == 9152567528369059802L || method == 2915881009400597976L) {
            Object query = in.readObject();
            // The JDK wraps even a null QueryExp. Never deserialize the nested payload.
            if (query != null && !new MarshalledObject<>(null).equals(query))
                throw new UnsupportedOperationException("QueryExp");
            noSubject(in);
            return method == 9152567528369059802L ? beans.queryNames(name, null) : beans.queryMBeans(name, null);
        }
        throw new UnsupportedOperationException("Unsupported JMX operation");
    }

    private static void noSubject(ObjectInputStream in) throws Exception {
        if (in.readObject() != null) throw new UnsupportedOperationException("Subject delegation");
    }
}
