import java.net.*;
import java.util.Arrays;

@SuppressWarnings({"deprecation", "removal"})
public class LegacySocketProbe {
    public static void main(String[] args) throws Exception {
        for (Class<?> type : new Class<?>[]{String.class, InetAddress.class}) {
            Class<?>[] errors = Socket.class.getConstructor(type, int.class, boolean.class).getExceptionTypes();
            System.out.println(errors.length + "/" + errors[0].getName());
        }
        InetAddress loop = InetAddress.getByName("127.0.0.1");
        try (ServerSocket server = new ServerSocket(0, 1, loop)) {
            server.setSoTimeout(2000);
            for (boolean named : new boolean[]{false, true}) {
                int port = server.getLocalPort();
                try (Socket client = named ? new Socket("127.0.0.1", port, true)
                                           : new Socket(loop, port, true);
                     Socket peer = server.accept()) {
                    peer.setSoTimeout(2000);
                    client.getOutputStream().write(42);
                    System.out.println(peer.getInputStream().read() + "/" + client.isConnected());
                }
            }
        }
        try (DatagramSocket receiver = new DatagramSocket(0, loop)) {
            receiver.setSoTimeout(2000);
            int port = receiver.getLocalPort();
            for (int i = 0; i < 3; i++) {
                try (Socket client = i == 0 ? new Socket(loop, port, false)
                        : new Socket(i == 1 ? "127.0.0.1" : null, port, false)) {
                    client.setSoTimeout(2000);
                    System.out.println(client.isBound() + "/" + client.isConnected() + "/"
                            + client.getInetAddress().equals(loop) + "/" + (client.getPort() == port));
                    client.getOutputStream().write(new byte[]{1, 2, 3, 4}, 1, 2);
                    DatagramPacket packet = new DatagramPacket(new byte[8], 8);
                    receiver.receive(packet);
                    System.out.println(packet.getLength() + "/" + (packet.getPort() == client.getLocalPort()));
                    receiver.send(packet);
                    byte[] reply = new byte[4];
                    int n = client.getInputStream().read(reply, 1, 3);
                    System.out.println(n + "/" + Arrays.toString(reply));
                    byte[] large = new byte[32768];
                    large[large.length - 1] = 42;
                    receiver.send(new DatagramPacket(large, large.length, packet.getSocketAddress()));
                    large[large.length - 1] = 0;
                    System.out.println(client.getInputStream().read(large) + "/" + large[large.length - 1]);
                } catch (IllegalArgumentException e) {
                    System.out.println(e.getMessage());
                }
            }
            try {
                new Socket(loop, -1, false);
                throw new AssertionError();
            } catch (IllegalArgumentException e) {
                System.out.println(e.getMessage());
            }
            try {
                new Socket((InetAddress) null, port, false);
                throw new AssertionError();
            } catch (NullPointerException e) {
                System.out.println("null");
            }
        }
    }
}
