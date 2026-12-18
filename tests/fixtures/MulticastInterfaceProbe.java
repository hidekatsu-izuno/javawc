import java.net.*;

@SuppressWarnings("deprecation")
public class MulticastInterfaceProbe {
    public static void main(String[] args) throws Exception {
        NetworkInterface loop = NetworkInterface.getByInetAddress(InetAddress.getByName("127.0.0.1"));
        SocketOption<NetworkInterface> option = StandardSocketOptions.IP_MULTICAST_IF;
        try (MulticastSocket socket = new MulticastSocket((SocketAddress) null);
             DatagramSocket udp = new DatagramSocket((SocketAddress) null);
             Socket tcp = new Socket()) {
            System.out.println(socket.supportedOptions().contains(option) + "/" +
                    udp.supportedOptions().contains(option) + "/" + tcp.supportedOptions().contains(option));
            NetworkInterface initial = socket.getOption(option);
            System.out.println(initial == null ? "unset" : initial.getIndex() + "/" + initial.getName());
            NetworkInterface legacy = socket.getNetworkInterface();
            System.out.println(legacy.getIndex() + "/" + legacy.getName());
            System.out.println(socket.getOption(StandardSocketOptions.IP_MULTICAST_LOOP));
            socket.setOption(StandardSocketOptions.IP_MULTICAST_LOOP, true);
            System.out.println(socket.getLoopbackMode());
            System.out.println(udp.supportedOptions().contains(StandardSocketOptions.IP_MULTICAST_TTL)
                    + "/" + udp.supportedOptions().contains(StandardSocketOptions.IP_MULTICAST_LOOP)
                    + "/" + udp.supportedOptions().contains(StandardSocketOptions.SO_BROADCAST));
            System.out.println(socket.setOption(option, loop) == socket);
            System.out.println(socket.getNetworkInterface().equals(loop));
            socket.setNetworkInterface(loop);
            System.out.println(socket.getOption(option).equals(loop));
            try {
                udp.getOption(option);
                System.out.println("readable");
            } catch (UnsupportedOperationException expected) {
                System.out.println("unsupported read");
            }
            try {
                udp.setOption(option, loop);
            } catch (UnsupportedOperationException expected) {
                System.out.println("unsupported write");
                return;
            }
            System.out.println(udp.getOption(option).equals(loop));
            try {
                udp.setOption(option, null);
                throw new AssertionError();
            } catch (IllegalArgumentException expected) {
                System.out.println(udp.getOption(option).equals(loop));
            }
        }
    }
}
