import java.io.*;
import java.lang.reflect.Modifier;
import java.util.Arrays;

public class InputFieldsProbe {
    static class Bytes extends BufferedInputStream {
        Bytes() { super(new ByteArrayInputStream(new byte[]{1,2,3,4,5,6,7,8,9}), 3); }
        void show() {
            System.out.println(Arrays.toString(buf) + " " + pos + "/" + count + " " + markpos + "/" + marklimit);
        }
        void exercise() throws IOException {
            show();
            System.out.println(read());
            mark(5);
            show();
            for (int i = 0; i < 5; i++) System.out.println(read());
            show();
            reset();
            System.out.println(read());
            show();
            buf = new byte[]{30,31,32,33};
            count = 4;
            pos = 1;
            markpos = 2;
            marklimit = 12;
            System.out.println(read());
            reset();
            byte[] out = new byte[2];
            System.out.println(read(out) + " " + Arrays.toString(out));
            show();
            buf = new byte[]{6};
            pos = 1;
            count = 2;
            try { read(); }
            catch (ArrayIndexOutOfBoundsException e) { System.out.println("index " + pos); }
            pos = 0;
            try { read(out); }
            catch (ArrayIndexOutOfBoundsException e) { System.out.println("range " + pos); }
            close();
            show();
            try { reset(); } catch (IOException e) { System.out.println(e); }
        }
    }

    static class Chars extends CharArrayReader {
        Chars() { super("abcde".toCharArray(), 1, 3); }
        void show() {
            System.out.println(Arrays.toString(buf) + " " + pos + "/" + count + " " + markedPos);
        }
        void exercise() throws IOException {
            show();
            System.out.println(read());
            mark(2);
            System.out.println(skip(4));
            show();
            reset();
            System.out.println(read());
            buf = new char[]{'x','y','z'};
            pos = 0;
            markedPos = 1;
            count = 2;
            char[] out = new char[2];
            System.out.println(read(out) + " " + Arrays.toString(out));
            reset();
            System.out.println(read());
            show();
            pos = 3;
            System.out.println(read(out) + "/" + skip(1) + "/" + ready());
            count = 4;
            try { read(); }
            catch (ArrayIndexOutOfBoundsException e) { System.out.println("index " + pos); }
            pos = 2;
            try { read(out); }
            catch (ArrayIndexOutOfBoundsException e) { System.out.println("range " + pos); }
            close();
            show();
            try { read(); } catch (IOException e) { System.out.println(e); }
            buf = new char[]{'j'};
            count = 1;
            pos = 0;
            System.out.println(read());
        }
    }

    static void fields(Class<?> owner, String... names) throws Exception {
        for (String name : names) {
            java.lang.reflect.Field f = owner.getDeclaredField(name);
            System.out.println(Modifier.toString(f.getModifiers()) + " " + f.getType().getName() + " " + name);
        }
    }

    public static void main(String[] args) throws Exception {
        fields(BufferedInputStream.class, "buf", "count", "pos", "markpos", "marklimit");
        fields(CharArrayReader.class, "buf", "count", "pos", "markedPos");
        new Bytes().exercise();
        new Chars().exercise();
    }
}
