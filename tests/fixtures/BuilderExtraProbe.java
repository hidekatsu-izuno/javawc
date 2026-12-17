public class BuilderExtraProbe {
    static void units(CharSequence value) {
        for (int i = 0; i < value.length(); i++) {
            System.out.println((int) value.charAt(i));
        }
    }

    public static void main(String[] args) {
        StringBuffer b = new StringBuffer(0);
        b.ensureCapacity(-1);
        b.ensureCapacity(7);
        System.out.println(b.capacity());
        b.append("a\ud83d\ude00b");
        System.out.println(b.codePointAt(1));
        System.out.println(b.codePointBefore(3));
        System.out.println(b.codePointCount(1, 4));
        System.out.println(b.offsetByCodePoints(4, -2));
        char[] part = new char[3];
        b.getChars(1, 4, part, 0);
        System.out.println(new String(part));
        b.trimToSize();
        System.out.println(b.capacity());
        System.out.println(b.reverse() == b);
        System.out.println(b.toString());
        System.out.println(b.append(b).toString());
        StringBuilder s = new StringBuilder();
        s.ensureCapacity(42);
        System.out.println(s.capacity());
        s.insert(0, (Object) null).insert(1, 23).insert(0, true).insert(2, 123L)
                .insert(3, 12.5f).insert(1, -2.25).insert(0, part).insert(0, part, 2, 1)
                .insert(0, (CharSequence) b, 1, 3).insert(1, (CharSequence) null)
                .append(b).append((StringBuffer)null);
        System.out.println(s.toString().equals(both(b, part)));
        s.trimToSize();
        System.out.println(s.length() == s.capacity());
        units(new StringBuilder("\udc00\ud83d\ude00x\ud800").reverse());
        System.out.println(new StringBuffer().reverse().length());
        System.out.println(new StringBuilder("A").reverse().toString());
        System.out.println(new StringBuilder().append(b).codePointAt(1));
        try { b.insert(0, part, -1, 1); } catch (IndexOutOfBoundsException e) { System.out.println("array"); }
        try { s.insert(0, (CharSequence) b, 3, 1); } catch (IndexOutOfBoundsException e) { System.out.println("slice"); }
        BuilderModernProbe.run();
    }

    static String both(StringBuffer b, char[] part) {
        return new StringBuffer().insert(0, (Object) null).insert(1, 23).insert(0, true).insert(2, 123L)
                .insert(3, 12.5f).insert(1, -2.25).insert(0, part).insert(0, part, 2, 1)
                .insert(0, (CharSequence) b, 1, 3).insert(1, (CharSequence) null)
                .append(b).append((StringBuffer)null).toString();
    }
}
