public final class BuilderSequenceConstructorProbe {
    static final class Sequence implements CharSequence {
        private final String value;
        int lengthCalls;
        final StringBuilder read = new StringBuilder();

        Sequence(String value) { this.value = value; }
        public int length() { lengthCalls++; return value.length(); }
        public char charAt(int index) { read.append(index); return value.charAt(index); }
        public CharSequence subSequence(int first, int last) { throw new AssertionError("subSequence"); }
        public String toString() { throw new AssertionError("toString"); }
    }

    static final class BrokenLength implements CharSequence {
        final int size;

        BrokenLength(int size) { this.size = size; }
        public int length() { return size; }
        public char charAt(int index) { throw new AssertionError("charAt"); }
        public CharSequence subSequence(int first, int last) { throw new AssertionError("subSequence"); }
    }

    public static void main(String[] args) {
        Sequence latin = new Sequence("latin");
        StringBuilder first = new StringBuilder(latin);
        System.out.println("latin:" + first + ":" + first.capacity() + ":" + latin.lengthCalls + ":" + latin.read);
        Sequence utf16 = new Sequence("xβ😀y");
        StringBuffer second = new StringBuffer(utf16);
        System.out.println("utf16:" + second + ":" + second.capacity() + ":" + utf16.lengthCalls + ":" + utf16.read);

        StringBuilder mutable = new StringBuilder("snapshot");
        StringBuffer fromBuilder = new StringBuffer((CharSequence) mutable);
        mutable.delete(0, mutable.length()).append("later value");
        StringBuilder fromBuffer = new StringBuilder((CharSequence) fromBuilder);
        fromBuilder.deleteCharAt(2);
        System.out.println("copies:" + fromBuilder + ":" + fromBuffer + ":" + fromBuffer.capacity());
        System.out.println("strings:" + new StringBuilder((CharSequence) "α") + ":" + new StringBuffer((CharSequence) "").capacity());

        try { new StringBuilder((CharSequence) null); }
        catch (NullPointerException e) { System.out.println("null"); }
        for (int length : new int[]{-1, -17}) {
            try { new StringBuilder(new BrokenLength(length)); }
            catch (RuntimeException e) { System.out.println(e.getClass().getSimpleName() + ":" + e.getMessage()); }
        }
    }
}
