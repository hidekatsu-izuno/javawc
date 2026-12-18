import java.io.IOException;
import java.net.*;
import javax.net.ssl.SSLSocketFactory;

public class SocketUrgentProbe {
    private static void failure(Socket socket) throws Exception {
        try {
            socket.sendUrgentData(65);
            throw new AssertionError();
        } catch (IOException e) {
            System.out.println(e.getClass().getName() + "/" + e.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        InetAddress loop = InetAddress.getByName("127.0.0.1");
        try (Socket fresh = new Socket()) {
            failure(fresh);
        }
        try (Socket tls = SSLSocketFactory.getDefault().createSocket()) {
            failure(tls);
            try {
                tls.setOOBInline(true);
                throw new AssertionError();
            } catch (SocketException e) {
                System.out.println(e.getMessage());
            }
            try {
                tls.getOOBInline();
                throw new AssertionError();
            } catch (SocketException e) {
                System.out.println(e.getMessage());
            }
        }
        try (ServerSocket listener = new ServerSocket(0, 1, loop);
             Socket client = new Socket(loop, listener.getLocalPort());
             Socket peer = listener.accept()) {
            peer.setSoTimeout(3000);
            peer.setOOBInline(true);
            client.getOutputStream().write(33);
            client.sendUrgentData(0x1234);
            client.getOutputStream().write(42);
            for (int i = 0; i < 3; i++) System.out.println(peer.getInputStream().read());
            client.sendUrgentData(-1);
            System.out.println(peer.getInputStream().read());
            peer.setOOBInline(false);
            client.sendUrgentData(1);
            client.getOutputStream().write(99);
            System.out.println(peer.getInputStream().read());
            client.shutdownOutput();
            failure(client);
            client.close();
            failure(client);
        }
    }
}
