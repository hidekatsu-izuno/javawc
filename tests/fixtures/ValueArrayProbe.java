public class ValueArrayProbe {
    static int integers(int n, int seed) {
        Integer[] data = new Integer[n];
        for (int i = 0; i < data.length; i++) {
            if ((i & 3) != 1) data[i] = seed + i * 31;
            if ((i & 7) == 0) data[i] = null;
            if ((i & 15) == 0) data[i] = 0;
        }
        int hash = 1;
        for (int i = n - 1; i >= 0; i--)
            hash = 31 * hash + (data[i] == null ? -1 : data[i]);
        return hash;
    }

    static int fixed(int seed) {
        int hash = 1;
        for (int i = 0; i < 9; i++) {
            Integer[] values = new Integer[32];
            if ((i & 1) == 0) values[31] = seed + i;
            values[0] = 0;
            values[1] = seed;
            values[1] = null;
            hash = hash * 31 + (values[31] == null ? -1 : values[31]);
            if (values[0] == null || values[1] != null) throw new AssertionError();
        }
        return hash;
    }

    static int strings(int n) {
        String[] data = new String[n];
        for (int i = 0; i < n; i++)
            if ((i & 3) != 1) data[i] = String.valueOf((char)(i * 0xd800));
        int hash = 0;
        for (int i = n - 1; i >= 0; i--)
            if (data[i] != null) hash = hash * 31 + data[i].length()
                + data[i].hashCode() + data[i].charAt(0) + data[i].codePointAt(0);
        return hash;
    }

    static long narrow(boolean flag, byte b, char c, short s) {
        Boolean[] booleans = new Boolean[2];
        Byte[] bytes = new Byte[2];
        Character[] chars = new Character[2];
        Short[] shorts = new Short[2];
        booleans[0] = flag;
        bytes[0] = b;
        chars[0] = c;
        shorts[0] = s;
        return (booleans[0] ? 0x4000000000000L : 0L) + ((long)bytes[0] << 32)
            + ((long)chars[0] << 16) + shorts[0];
    }

    static long wide(long n, float f, double d) {
        Long[] longs = new Long[3];
        Float[] floats = new Float[3];
        Double[] doubles = new Double[3];
        longs[2] = n;
        floats[2] = f;
        doubles[2] = d;
        return longs[2] ^ Float.floatToRawIntBits(floats[2]) ^ Double.doubleToRawLongBits(doubles[2]);
    }

    static int unbox(int n, int index) {
        Integer[] data = new Integer[n];
        data[0] = 17;
        data[0] = null;
        return data[index];
    }

    static int nullChar() {
        String[] data = new String[2];
        data[0] = Character.toString('x');
        return data[1].charAt(0);
    }

    static int escapes(int seed) {
        Integer[] a = new Integer[2];
        a[0] = seed;
        Object[] alias = a;
        int result = a[0] == alias[0] ? a[0] : -1;
        try { alias[1] = "bad"; }
        catch (ArrayStoreException ex) { result++; }
        return result;
    }

    static boolean identity(int n) {
        Integer[] a = new Integer[2];
        a[0] = n;
        a[1] = n;
        return a[0] == a[1] && a[0].intValue() == n;
    }

    static String[] expose(int n) {
        String[] a = new String[2];
        a[0] = String.valueOf((char)n);
        if (a[0].length() != 1) throw new AssertionError();
        return a;
    }

    public static void main(String[] args) {
        for (int n : new int[]{0,1,31,32,33,63,64,65,255,1024}) {
            System.out.println(integers(n, Integer.MIN_VALUE));
            System.out.println(integers(n, Integer.MAX_VALUE));
            System.out.println(strings(n));
            System.out.println(fixed(n));
        }
        System.out.println(narrow(true, (byte)-128, '\uffff', (short)-32768));
        System.out.println(narrow(false, (byte)127, '\ud800', (short)32767));
        System.out.println(wide(Long.MAX_VALUE, -0.0f, Double.NaN));
        System.out.println(wide(Long.MIN_VALUE, Float.NaN, -0.0));
        for (int n : new int[]{-1,0,1,2}) {
            try { System.out.println(unbox(n, 1)); }
            catch (NullPointerException ex) { System.out.println(ex.getMessage()); }
            catch (RuntimeException ex) { System.out.println(ex.getClass().getName()); }
        }
        try { System.out.println(nullChar()); }
        catch (NullPointerException ex) { System.out.println(ex.getMessage()); }
        System.out.println(escapes(1000));
        System.out.println(identity(1));
        System.out.println(identity(1000));
        System.out.println(expose(65)[0]);
    }
}
