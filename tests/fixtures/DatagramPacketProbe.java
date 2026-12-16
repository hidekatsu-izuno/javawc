import java.net.*;

public class DatagramPacketProbe {
    static void describe(DatagramPacket p) {
        System.out.println(p.getOffset() + "/" + p.getLength() + "/" + p.getData().length + ":" +
                (p.getAddress() == null ? "-" : p.getAddress().getHostAddress()) + ":" + p.getPort());
    }

    public static void main(String[] args) throws Exception {
        byte[] buffer = new byte[9];
        InetAddress ip = InetAddress.getByAddress(new byte[] {127, 0, 0, 1});
        InetSocketAddress socket = new InetSocketAddress(ip, 99);
        describe(new DatagramPacket(buffer, 7));
        describe(new DatagramPacket(buffer, 2, 7));
        describe(new DatagramPacket(buffer, 6, ip, 42));
        describe(new DatagramPacket(buffer, 5, 1, ip, 65535));
        describe(new DatagramPacket(buffer, 5, socket));
        DatagramPacket packet = new DatagramPacket(buffer, 3, 3, socket);
        describe(packet);
        packet.getData()[packet.getOffset()] = 23;
        System.out.println((packet.getData() == buffer) + ":" + buffer[3]);
        packet.setLength(6);
        packet.setPort(100);
        InetSocketAddress view = (InetSocketAddress) packet.getSocketAddress();
        System.out.println(view.getAddress().getHostAddress() + ":" + view.getPort());
        try { packet.setPort(-1); } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { packet.setPort(65536); } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { packet.setLength(7); } catch (IllegalArgumentException e) { System.out.println("length"); }
        try { packet.setData(buffer, 2, Integer.MAX_VALUE); } catch (IllegalArgumentException e) { System.out.println("overflow"); }
        try { packet.setData(null); } catch (NullPointerException e) { System.out.println(e.getMessage()); }
        try { packet.setSocketAddress(null); } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { packet.setSocketAddress(InetSocketAddress.createUnresolved("name", 1)); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        describe(packet);
        packet.setData(new byte[4]);
        packet.setAddress(null);
        describe(packet);
        packet.setData(buffer, buffer.length, 0);
        packet.setSocketAddress(socket);
        describe(packet);
    }
}
