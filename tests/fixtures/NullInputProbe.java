import java.io.*;

public class NullInputProbe {
    public static void main(String[] args) throws Exception {
        InputStream input = InputStream.nullInputStream();
        InputStream other = InputStream.nullInputStream();
        System.out.println(input == other);
        System.out.println(input.read());
        System.out.println(input.available());
        System.out.println(input.read(new byte[2]));
        System.out.println(input.read(new byte[0]));
        System.out.println(input.readAllBytes().length);
        System.out.println(input.readNBytes(Integer.MAX_VALUE).length);
        System.out.println(input.readNBytes(new byte[2], 0, 1));
        System.out.println(input.skip(Long.MAX_VALUE));
        System.out.println(input.transferTo(new ByteArrayOutputStream()));
        System.out.println(input.markSupported());
        input.close();
        input.close();
        System.out.println(other.read());
        System.out.println(input.read(new byte[1], 1, 0));
        try { input.read(); throw new AssertionError(); }
        catch (IOException e) { System.out.println(e.getMessage()); }
        try { input.available(); throw new AssertionError(); }
        catch (IOException e) { System.out.println(e.getMessage()); }
        try { input.skip(0); throw new AssertionError(); }
        catch (IOException e) { System.out.println(e.getMessage()); }
        try { input.readNBytes(-1); throw new AssertionError(); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { input.transferTo(null); throw new AssertionError(); }
        catch (NullPointerException e) { System.out.println(e.getClass().getSimpleName()); }
        try { input.read(new byte[1], 2, 0); throw new AssertionError(); }
        catch (IndexOutOfBoundsException e) { System.out.println(e.getClass().getSimpleName()); }
    }
}
