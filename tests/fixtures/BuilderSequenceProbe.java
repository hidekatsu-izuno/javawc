public class BuilderSequenceProbe {
    static class Sequence implements CharSequence {
        final String text;
        int reads;

        Sequence(String text) { this.text = text; }
        public int length() { return text.length(); }
        public char charAt(int index) { reads++; return text.charAt(index); }
        public CharSequence subSequence(int start, int end) { return text.substring(start, end); }
        public String toString() { return "this method should not be called"; }
    }

    public static void main(String[] args) {
        Sequence sequence = new Sequence("abλ界");
        StringBuilder builder = new StringBuilder(1);
        System.out.println(builder.append(sequence) == builder);
        System.out.println(builder.append(sequence, 1, 3));
        System.out.println(builder.append((CharSequence) builder));
        System.out.println(builder.append((CharSequence) null, 1, 3));
        System.out.println(builder.append((CharSequence) "!"));
        System.out.println(sequence.reads);

        StringBuffer buffer = new StringBuffer();
        System.out.println(buffer.append(sequence, 0, 1) == buffer);
        System.out.println(buffer.append((CharSequence) null));
        try {
            buffer.append(sequence, 1, 5);
        } catch (IndexOutOfBoundsException ex) {
            System.out.println(ex.getMessage());
        }
        System.out.println(buffer);

        sequence.reads = 0;
        System.out.println(new StringBuilder("界").append(sequence));
        System.out.println(new StringBuilder().append('界').append(sequence));
        System.out.println(sequence.reads);
    }
}
