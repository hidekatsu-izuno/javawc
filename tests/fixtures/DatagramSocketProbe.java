import java.net.*;
import java.util.Arrays;

public class DatagramSocketProbe {
    public static void main(String[] args) throws Exception {
        InetAddress loop = InetAddress.getByName("127.0.0.1");
        DatagramSocket sender = new DatagramSocket((SocketAddress) null);
        try (DatagramSocket target = new DatagramSocket(0, loop)) {
            System.out.println(sender.isBound() + "/" + sender.isConnected() + "/" + sender.getLocalPort());
            sender.setReuseAddress(true);
            sender.setBroadcast(false);
            System.out.println(sender.supportedOptions().contains(StandardSocketOptions.SO_BROADCAST));
            System.out.println(sender.setOption(StandardSocketOptions.SO_REUSEADDR, true) == sender);
            System.out.println(sender.getOption(StandardSocketOptions.SO_BROADCAST));
            System.out.println(sender.getReuseAddress() + "/" + sender.getBroadcast());
            sender.bind(new InetSocketAddress(loop, 0));
            target.setSoTimeout(1500);
            System.out.println(target.isBound() + "/" + (target.getLocalPort() > 0) + "/" + target.getSoTimeout());
            System.out.println(target.getLocalAddress().equals(loop));
            byte[] data = {9, 1, 2, 3, 9};
            DatagramPacket packet = new DatagramPacket(data, 1, 1, target.getLocalSocketAddress());
            byte[] bytes = {8, 8, 8, 8, 8};
            DatagramPacket received = new DatagramPacket(bytes, 1, 3);
            sender.send(packet);
            target.receive(received);
            System.out.println(Arrays.toString(bytes) + "/" + received.getLength());
            System.out.println(received.getAddress().equals(loop) + "/" + (received.getPort() == sender.getLocalPort()));
            sender.connect(target.getLocalSocketAddress());
            System.out.println(sender.isConnected() + "/" + (sender.getPort() == target.getLocalPort()));
            packet = new DatagramPacket(data, 1, 3);
            sender.send(packet);
            target.receive(received);
            System.out.println(Arrays.toString(bytes) + "/" + received.getLength());
            System.out.println(packet.getPort() == target.getLocalPort());
            sender.disconnect();
            System.out.println(sender.isConnected() + "/" + sender.getPort());
            target.setSoTimeout(20);
            try { target.receive(received); throw new AssertionError(); }
            catch (SocketTimeoutException expected) { System.out.println("timeout"); }
        } finally {
            sender.close();
        }
        System.out.println(sender.isClosed() + "/" + sender.isBound() + "/" + sender.getLocalPort());
        try (MulticastSocket multicast = new MulticastSocket((SocketAddress) null)) {
            multicast.setTimeToLive(7);
            multicast.setLoopbackMode(true);
            System.out.println(multicast.getTimeToLive() + "/" + multicast.getLoopbackMode() + "/" + multicast.getReuseAddress());
        }
    }
}
