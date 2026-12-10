import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.SocketException;

public class ClassicSocketOptionsProbe {
    public static void main(String[] args) throws Exception {
        InetAddress loopback = InetAddress.getByAddress(new byte[] {127, 0, 0, 1});
        try (ServerSocket listener = new ServerSocket(); Socket client = new Socket()) {
            listener.setReceiveBufferSize(32768);
            listener.setReuseAddress(false);
            listener.setPerformancePreferences(0, 1, 2);
            client.setReceiveBufferSize(16384);
            client.setSendBufferSize(24576);
            client.setKeepAlive(true);
            client.setReuseAddress(true);
            client.setTcpNoDelay(true);
            client.setOOBInline(true);
            client.setSoLinger(true, 1);
            client.setPerformancePreferences(1, 2, 3);
            System.out.println("client-before=" + client.getReceiveBufferSize() + "," +
                client.getSendBufferSize() + "," + client.getKeepAlive() + "," +
                client.getReuseAddress() + "," + client.getTcpNoDelay() + "," +
                client.getOOBInline() + "," + client.getSoLinger());
            System.out.println("listener-before=" + listener.getReceiveBufferSize() + "," +
                listener.getReuseAddress());

            listener.bind(new InetSocketAddress(loopback, 0));
            client.connect(listener.getLocalSocketAddress());
            try (Socket peer = listener.accept()) {
                System.out.println("bound-options=" + listener.getReceiveBufferSize() + "," +
                    listener.getReuseAddress() + "," + client.getSendBufferSize() + "," +
                    client.getReceiveBufferSize() + "," + client.getKeepAlive());
                client.setTcpNoDelay(false);
                client.setSoLinger(false, -1);
                client.setSendBufferSize(32768);
                listener.setReceiveBufferSize(49152);
                System.out.println("live-options=" + client.getSendBufferSize() + "," +
                    listener.getReceiveBufferSize() + "," + client.getSoLinger() + "," +
                    client.getTcpNoDelay());
                client.getOutputStream().write(41);
                System.out.println("payload=" + peer.getInputStream().read());
                try {
                    peer.setSendBufferSize(0);
                } catch (IllegalArgumentException expected) {
                    System.out.println("range=" + expected.getClass().getSimpleName());
                }
            }
            client.close();
            listener.close();
            try {
                client.getKeepAlive();
            } catch (SocketException expected) {
                System.out.println("client-closed=" + expected.getClass().getSimpleName());
            }
            try {
                listener.setReceiveBufferSize(4096);
            } catch (SocketException expected) {
                System.out.println("listener-closed=" + expected.getClass().getSimpleName());
            }
        }
    }
}
