import java.net.InetAddress;
import java.net.UnknownHostException;
import java.util.HashMap;

public class InetAddressLookupProbe {
    private static void lookup(String name) throws Exception {
        InetAddress[] list = InetAddress.getAllByName(name);
        StringBuilder result = new StringBuilder();
        result.append(name).append(':').append(list.getClass().getName()).append(':');
        for (InetAddress address : list) {
            result.append(address.getHostAddress()).append('/').append(address.hashCode()).append(',');
        }
        result.append(InetAddress.getByName(name).equals(list[0]));
        System.out.println(result);
    }

    private static void compare(String name, InetAddress first, InetAddress second) {
        System.out.println(name + ':' + first.equals(second) + ':' + second.equals(first) + ':'
                + first.hashCode() + ':' + second.hashCode());
    }

    public static void main(String[] args) throws Exception {
        lookup(null);
        lookup("");
        lookup("127.1");
        lookup("192.168.0.1");
        lookup("[::1]");
        lookup("::ffff:127.1.2.3");
        lookup("2001:db8:abff:bc80:1234:5678:9abc:def0");
        lookup("fe80::1234%4");
        lookup("localhost");

        InetAddress first = InetAddress.getByAddress("first", new byte[] {127, 1, 2, 3});
        InetAddress second = InetAddress.getByAddress("second", new byte[] {127, 1, 2, 3});
        compare("names", first, second);
        compare("different", first, InetAddress.getByName("127.1.2.4"));
        compare("mapped", first, InetAddress.getByName("::ffff:127.1.2.3"));
        compare("compatible", first, InetAddress.getByName("::127.1.2.3"));
        compare("scope", InetAddress.getByName("fe80::1234%4"), InetAddress.getByName("fe80::1234%7"));
        System.out.println("other:" + first.equals(null) + ':' + first.equals("127.1.2.3"));

        HashMap<InetAddress, String> map = new HashMap<>();
        map.put(first, "same");
        System.out.println("key:" + map.get(second));
        InetAddress[] result = InetAddress.getAllByName("127.1.2.3");
        result[0] = null;
        System.out.println("fresh:" + InetAddress.getAllByName("127.1.2.3")[0].getHostAddress());
        try {
            Object[] objects = result;
            objects[0] = "invalid";
        } catch (ArrayStoreException expected) {
            System.out.println("array store");
        }
        try {
            InetAddress.getAllByName("[127.0.0.1]");
        } catch (UnknownHostException expected) {
            System.out.println("invalid bracketed IPv4");
        }
        if (args.length != 0) {
            lookup(args[0]);
        }
    }
}
