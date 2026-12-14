public class ImmediateUnboxingProbe {
    static int calls;
    static int next(int n) {
        calls++;
        if (n == 3) throw new IllegalStateException();
        return n;
    }
    static double local(long x) {
        Long boxed = x;
        return boxed.doubleValue();
    }
    static char letter(char c) {
        String single = Character.toString(c);
        return single.charAt(0);
    }
    static int repeated(int x) {
        Integer boxed = x;
        int first = boxed.intValue();
        try {
            return next(first);
        } catch (IllegalStateException expected) {
            return boxed.intValue() + 1;
        }
    }
    static Integer published;
    static int publish(int n) {
        published = Integer.valueOf(n);
        return published.intValue();
    }
    static int choose(boolean first, int x) {
        Integer value = first ? Integer.valueOf(x) : null;
        return value.intValue();
    }
    public static void main(String[] args) {
        long hash = 0;
        for (int x : new int[]{Integer.MIN_VALUE,-129,-128,-1,0,1,127,128,65535,Integer.MAX_VALUE}) {
            hash = hash * 31 + (Boolean.valueOf(x < 0).booleanValue() ? 1 : 0);
            hash = hash * 31 + Byte.valueOf((byte)x).byteValue();
            hash = hash * 31 + Byte.valueOf((byte)x).longValue();
            hash = hash * 31 + Short.valueOf((short)x).shortValue();
            hash = hash * 31 + Character.valueOf((char)x).charValue();
            hash = hash * 31 + Integer.valueOf(x).intValue();
            hash = hash * 31 + Integer.valueOf(x).byteValue();
            hash = hash * 31 + Double.doubleToLongBits(local((long)x * x));
            hash = hash * 31 + Long.valueOf((long)x * x).longValue();
            hash = hash * 31 + Long.valueOf((long)x * x).intValue();
            hash = hash * 31 + Float.floatToIntBits(Float.valueOf((float)x).floatValue());
            hash = hash * 31 + Double.doubleToLongBits(Double.valueOf((double)x).doubleValue());
        }
        for (double x : new double[]{Double.NaN, -0.0, 0.0, -1.5, Double.MAX_VALUE, Double.NEGATIVE_INFINITY}) {
            hash = hash * 31 + Double.valueOf(x).intValue();
            hash = hash * 31 + Double.valueOf(x).longValue();
            hash = hash * 31 + Float.floatToIntBits(Double.valueOf(x).floatValue());
            hash = hash * 31 + Double.doubleToLongBits(Double.valueOf(x).doubleValue());
        }
        for (char c : new char[]{0, 65, 127, 128, 255, 256, 0xd800, 0xdc00, 0xffff}) {
            hash = hash * 31 + letter(c);
            hash = hash * 31 + String.valueOf(c).length();
            hash = hash * 31 + (String.valueOf(c).isEmpty() ? 1 : 0);
            hash = hash * 31 + String.valueOf(c).hashCode();
            hash = hash * 31 + String.valueOf(c).charAt(0);
            hash = hash * 31 + Character.toString(c).codePointAt(0);
        }
        System.out.println(hash);
        try {
            String.valueOf('a').charAt(1);
            throw new AssertionError();
        } catch (StringIndexOutOfBoundsException expected) {
            System.out.println("bounds");
        }
        System.out.println(String.valueOf('x') == String.valueOf('x'));
        System.out.println(String.valueOf('x').intern() == "x");
        System.out.println(String.valueOf((char)next(2)).length());
        for(int i=0;i<5;i++) {
            try { System.out.println(Integer.valueOf(next(i)).longValue()); }
            catch(IllegalStateException e) { System.out.println("exception"); }
        }
        System.out.println(repeated(3));
        System.out.println(calls);
        System.out.println(publish(1000) == published.intValue());
        System.out.println(Integer.valueOf(42) == Integer.valueOf(42));
        System.out.println(Integer.valueOf("1234").intValue());
        System.out.println(choose(true, 7));
        try { choose(false, 0); throw new AssertionError(); }
        catch(NullPointerException expected) { System.out.println("null"); }
    }
}
