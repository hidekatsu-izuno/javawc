import java.io.IOException;
import java.net.ServerSocket;
import java.net.Socket;
import java.rmi.server.*;

public final class RmiSocketFactoryProbe extends RMISocketFactory {
    private final RMISocketFactory delegate = getDefaultSocketFactory();
    private int connections;
    private int listeners;

    public Socket createSocket(String host, int port) throws IOException {
        connections++;
        return delegate.createSocket(host, port);
    }

    public ServerSocket createServerSocket(int port) throws IOException {
        listeners++;
        return delegate.createServerSocket(port);
    }

    public static void main(String[] args) throws Exception {
        RMISocketFactory original = getDefaultSocketFactory();
        System.out.println((getSocketFactory() == null) + "/" + (getFailureHandler() == null));
        setSocketFactory(null);
        RmiSocketFactoryProbe selected = new RmiSocketFactoryProbe();
        setSocketFactory(selected);
        System.out.println((getSocketFactory() == selected) + "/" + (original == getDefaultSocketFactory()));
        try {
            setSocketFactory(null);
            throw new AssertionError();
        } catch (IOException expected) {
            System.out.println(expected.getClass().getName() + "/" + expected.getMessage());
        }
        RMIFailureHandler handler = ex -> ex instanceof IOException;
        setFailureHandler(handler);
        System.out.println((handler == getFailureHandler()) + "/" + getFailureHandler().failure(new IOException()));
        setFailureHandler(ex -> false);
        System.out.println(getFailureHandler().failure(new IOException()));
        setFailureHandler(null);
        System.out.println(getFailureHandler() == null);
        RMIServerSocketFactory server = getSocketFactory();
        RMIClientSocketFactory client = getSocketFactory();
        try (ServerSocket listener = server.createServerSocket(0);
             Socket socket = client.createSocket("127.0.0.1", listener.getLocalPort());
             Socket peer = listener.accept()) {
            socket.getOutputStream().write(123);
            System.out.println(peer.getInputStream().read());
            peer.getOutputStream().write(234);
            System.out.println(socket.getInputStream().read());
        }
        System.out.println(selected.connections + "/" + selected.listeners);
    }
}
