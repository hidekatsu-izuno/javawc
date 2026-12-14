public class ConstantDecodingProbe {
    private static void range(byte[] bytes, int offset, int length) throws Exception {
        try {
            System.out.println(new String(bytes, offset, length, "UnicodeLittleUnmarked").hashCode());
        } catch (NullPointerException | IndexOutOfBoundsException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) throws Exception {
        for (byte[] bytes : new byte[][] {{}, {65, 0, -1}, {-2, -1, 0, 65}, {-32, -128, -128, 0}}) {
            System.out.println(new String(bytes, "uTf8").hashCode());
            System.out.println(new String(bytes, "UTF-16").hashCode());
            System.out.println(new String(bytes, "UTF-16BE").hashCode());
            System.out.println(new String(bytes, "UTF-16LE").hashCode());
            System.out.println(new String(bytes, "ASCII").hashCode());
            System.out.println(new String(bytes, "ISO8859_1").hashCode());
            System.out.println(new String(bytes, "UTF_32").hashCode());
            System.out.println(new String(bytes, "X-UTF-32BE").hashCode());
            System.out.println(new String(bytes, "UTF_32LE").hashCode());
            range(bytes, 0, bytes.length);
            range(bytes, 1, bytes.length - 1);
            range(bytes, -1, 0);
            range(bytes, 1, Integer.MAX_VALUE);
        }
        range(null, 0, 0);
        try {
            System.out.println(new String(new byte[] {-1}, "default").hashCode());
        } catch (java.io.UnsupportedEncodingException expected) {
            System.out.println("unsupported default");
        }
        try {
            String name = args.length == 0 ? null : "UTF-8";
            new String(new byte[0], name);
            throw new AssertionError("null name");
        } catch (NullPointerException expected) {
            System.out.println("null name");
        }
    }
}
