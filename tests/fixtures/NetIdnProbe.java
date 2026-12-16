import java.net.IDN;

public class NetIdnProbe {
    static void encode(String name, int flags) {
        try {
            String ascii = IDN.toASCII(name, flags);
            System.out.println(ascii);
            System.out.println(IDN.toUnicode(ascii, flags));
        } catch (IllegalArgumentException ex) {
            System.out.println("invalid");
        }
    }
    public static void main(String[] args) {
        System.out.println(IDN.toASCII("Bücher。Example．COM｡"));
        System.out.println(IDN.toUnicode("XN--bcher-kva。Example.COM."));
        System.out.println(IDN.toUnicode("xn--.bad..example"));
        encode("日本語.jp", 0);
        encode("faß.de", 0);
        encode("مثال.test", 0);
        encode("aא", 0);
        encode("a..b", 0);
        encode("。", 0);
        encode("", 0);
        encode("abc_def", 0);
        encode("abc_def", IDN.USE_STD3_ASCII_RULES);
        encode("-ok", IDN.USE_STD3_ASCII_RULES);
        encode("0123456789012345678901234567890123456789012345678901234567890123", 0);
        encode("🙂", 0);
        encode("🙂", IDN.ALLOW_UNASSIGNED);
        encode("\ud800", 0);
        try { IDN.toASCII(null); } catch (NullPointerException ex) { System.out.println("null"); }
    }
}
