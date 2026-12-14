import java.io.StringReader;
import java.io.Writer;

public class NullWriterProbe {
    static final class Sequence implements CharSequence {
        int calls;
        public int length() { calls++; return 3; }
        public char charAt(int i) { throw new AssertionError(); }
        public CharSequence subSequence(int start, int end) { throw new AssertionError(); }
        public String toString() { throw new AssertionError(); }
    }

    static void attempt(Writer w, int op) throws Exception {
        switch (op) {
            case 0: w.write(65); break;
            case 1: w.write("ok"); break;
            case 2: w.write("ok", 2, 0); break;
            case 3: w.write(new char[0]); break;
            case 4: w.write(new char[1], 0, 1); break;
            case 5: w.append('x'); break;
            case 6: w.append(null); break;
            case 7: w.append(null, -1, 10); break;
            case 8: w.flush(); break;
            case 9: w.write((String)null); break;
            case 10: w.write((char[])null); break;
            case 11: w.write((String)null, 0, 0); break;
            case 12: w.write((char[])null, 0, 0); break;
            case 13: w.write("abc", 2, Integer.MAX_VALUE); break;
            case 14: w.write(new char[3], -1, 1); break;
            case 15: w.append("abc", 2, 1); break;
            case 16: ((Appendable)w).append('z'); break;
            default: throw new AssertionError();
        }
    }

    public static void main(String[] args) throws Exception {
        Writer w = Writer.nullWriter();
        Writer other = Writer.nullWriter();
        System.out.println(w.getClass().getName());
        System.out.println(w == other);
        Sequence sequence = new Sequence();
        System.out.println(w.append('a').append(sequence).append(sequence, 0, 3) == w);
        Appendable app = w;
        System.out.println(app.append(sequence).append(sequence, 1, 2).append('z') == w);
        System.out.println(sequence.calls);
        System.out.println(new StringReader("a\ud83d\ude00b").transferTo(w));
        for (int round = 0; round < 2; round++) {
            for (int op = 0; op < 17; op++) {
                try {
                    attempt(w, op);
                    System.out.println(op + " ok");
                } catch (Exception e) {
                    System.out.println(op + " " + e);
                }
            }
            w.close();
            w.close();
        }
        other.write("still open");
        other.close();
    }
}
