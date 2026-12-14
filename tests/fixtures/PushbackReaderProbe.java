import java.io.FilterReader;
import java.io.IOException;
import java.io.PushbackReader;
import java.io.Reader;
import java.io.StringReader;

public class PushbackReaderProbe {
    static class Filter extends FilterReader {
        Filter(Reader source) { super(source); }
        boolean uses(Reader source) { return in == source && lock == source; }
        void replace(Reader source) { in = source; }
        public int read() throws IOException {
            int c = super.read();
            return c == 'a' ? 'A' : c;
        }
    }

    static class Source extends StringReader {
        int closes;

        Source(String text) { super(text); }

        public boolean ready() { return false; }

        public void close() {
            closes++;
            super.close();
        }
    }

    public static void main(String[] args) throws Exception {
        StringReader source = new StringReader("abcde");
        Filter filter = new Filter(source);
        System.out.println(filter.uses(source));
        System.out.println(filter.ready());
        System.out.println(filter.markSupported());
        filter.mark(6);
        System.out.println(filter.read());
        filter.reset();
        char[] dst = new char[6];
        System.out.println(filter.read(dst, 0, 3));
        System.out.println(new String(dst, 0, 3));
        System.out.println(filter.skip(1));
        System.out.println(filter.read());
        filter.replace(new StringReader("x"));
        System.out.println(filter.read());
        filter.close();
        try { filter.read(); } catch (IOException e) { System.out.println(e); }
        try { new Filter(null); } catch (NullPointerException e) { System.out.println(e); }
        try { new PushbackReader(source, 0); }
        catch (IllegalArgumentException e) { System.out.println(e); }

        Source second = new Source("xy");
        PushbackReader r = new PushbackReader(second, 5);
        System.out.println(r.ready());
        System.out.println(r.markSupported());
        try { r.mark(0); } catch (IOException e) { System.out.println(e); }
        try { r.reset(); } catch (IOException e) { System.out.println(e); }
        try { r.read(null, 0, 1); } catch (NullPointerException e) { System.out.println(e); }
        try { r.unread((char[])null); } catch (NullPointerException e) { System.out.println(e); }
        try { r.read(dst, 5, 2); } catch (IndexOutOfBoundsException e) { System.out.println(e); }
        try { r.read(dst, -1, 0); } catch (IndexOutOfBoundsException e) { System.out.println(e); }
        r.unread("ab".toCharArray());
        r.unread("cde".toCharArray(), 1, 2);
        r.unread(0x10021);
        System.out.println(r.ready());
        try { r.unread('z'); } catch (IOException e) { System.out.println(e); }
        System.out.println(r.read());
        System.out.println(r.read(dst, 1, 0));
        System.out.println(r.read(dst, 1, 2));
        System.out.println(new String(dst, 1, 2));
        System.out.println(r.read(dst));
        System.out.println(new String(dst, 0, 4));
        System.out.println(r.read());
        r.unread(0xffff);
        System.out.println(r.read(dst));
        System.out.println((int)dst[0]);
        System.out.println(r.read(dst));
        r.close();
        r.close();
        System.out.println(second.closes);
        try { r.ready(); } catch (IOException e) { System.out.println(e); }
        try { r.read(); } catch (IOException e) { System.out.println(e); }
        try { r.unread(1); } catch (IOException e) { System.out.println(e); }
        try { r.skip(-1); } catch (IllegalArgumentException e) { System.out.println(e); }

        PushbackReader skip = new PushbackReader(new StringReader("123"), 3);
        skip.unread("abc".toCharArray());
        System.out.println(skip.skip(1));
        System.out.println(skip.read());
        System.out.println(skip.skip(3));
        System.out.println(skip.read());
        System.out.println(skip.skip(Long.MAX_VALUE));
        PushbackReader one = new PushbackReader(new StringReader(""));
        one.unread('x');
        try { one.unread(new char[] {'x'}); } catch (IOException e) { System.out.println(e); }
        System.out.println(one.read());
    }
}
