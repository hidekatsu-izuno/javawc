import java.net.*;

@SuppressWarnings("deprecation")
public class MulticastSendProbe {
    public static void main(String[] args) throws Exception {
        InetAddress loop = InetAddress.getByName("127.0.0.1");
        SocketOption<NetworkInterface> option = StandardSocketOptions.IP_MULTICAST_IF;
        System.out.println(option.name() + "/" + (option.type() == NetworkInterface.class));
        try (MulticastSocket sender = new MulticastSocket((SocketAddress) null);
             DatagramSocket receiver = new DatagramSocket(0, loop)) {
            receiver.setSoTimeout(1500);
            sender.setTimeToLive(201);
            DatagramPacket packet = new DatagramPacket(new byte[]{8, 9}, 1, 1,
                    receiver.getLocalSocketAddress());
            sender.send(packet, (byte) 255);
            DatagramPacket result = new DatagramPacket(new byte[2], 2);
            receiver.receive(result);
            System.out.println(result.getData()[0] + "/" + sender.getTimeToLive());
            try {
                sender.send(null, (byte) 0);
                throw new AssertionError();
            } catch (NullPointerException expected) {
                System.out.println(sender.getTimeToLive());
            }
        }
    }
}
