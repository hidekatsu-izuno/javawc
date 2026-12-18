import java.net.*;

public class AddressLiteralProbe {
    static String parse(String input, int kind) {
        try {
            InetAddress result;
            switch (kind) {
                case 0: result = InetAddress.ofLiteral(input); break;
                case 1: result = Inet4Address.ofLiteral(input); break;
                case 2: result = Inet4Address.ofPosixLiteral(input); break;
                default: result = Inet6Address.ofLiteral(input);
            }
            return result.getClass().getSimpleName() + "=" + result.getHostAddress();
        } catch (IllegalArgumentException e) {
            return "invalid";
        } catch (NullPointerException e) {
            return "null";
        }
    }

    public static void main(String[] args) {
        for (String input : new String[]{null, "", "127.0.0.1", "127.1", "0", "0127.0.0.010",
                "09.1", "255.16777215", "0xffffffff", "0377.0Xff.1.0", "0x7f.01", "1.2.3.0x100",
                "4294967295", "4294967296", "127.0.0.1 ", "0x", "1.2.", "256.0.0.0",
                "localhost", "[127.0.0.1]", "::1", "[::1]", "fe80::1%7", "::1%0", "::1%lo",
                "::ffff:127.0.0.1", "[::ffff:c000:201]", "2001:db8::1", "2001::1::2"}) {
            System.out.println(input + "|" + parse(input, 0) + "|" + parse(input, 1) + "|"
                    + parse(input, 2) + "|" + parse(input, 3));
        }
    }
}
