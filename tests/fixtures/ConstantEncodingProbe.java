import java.util.Arrays;

public class ConstantEncodingProbe {
    static byte[] utf8(String text) throws Exception {
        return text.getBytes("UTF8");
    }

    public static void main(String[] args) throws Exception {
        for (String text : new String[] {"", "abc", "Å日本🎶", "\ud800a\udc00"}) {
            byte[] a = utf8(text);
            byte[] b = utf8(text);
            if (a == b) throw new AssertionError("shared bytes");
            if (a.length != 0) a[0] ^= 1;
            System.out.println(Arrays.hashCode(b));
            System.out.println(Arrays.hashCode(text.getBytes("uTf-8")));
            System.out.println(Arrays.hashCode(text.getBytes("UTF-16")));
            System.out.println(Arrays.hashCode(text.getBytes("UTF-16BE")));
            System.out.println(Arrays.hashCode(text.getBytes("utf-16le")));
            System.out.println(Arrays.hashCode(text.getBytes("US-ASCII")));
            System.out.println(Arrays.hashCode(text.getBytes("ISO-8859-1")));
        }
        try {
            String charset = args.length == 0 ? null : "UTF-8";
            "x".getBytes(charset);
            throw new AssertionError("null charset");
        } catch (NullPointerException expected) {
            System.out.println("null charset");
        }
        try {
            utf8(null);
            throw new AssertionError("null receiver");
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }
}
