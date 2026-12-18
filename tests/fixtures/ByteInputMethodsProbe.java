import java.io.ByteArrayInputStream;
import java.lang.reflect.Method;
import java.util.Arrays;

public class ByteInputMethodsProbe {
    public static void main(String[] args) throws Exception {
        Method[] methods = ByteArrayInputStream.class.getDeclaredMethods();
        String[] entries = new String[methods.length];
        for (int i = 0; i < methods.length; i++) entries[i] = methods[i].toString();
        Arrays.sort(entries);
        for (String entry : entries) System.out.println(entry);
        ByteArrayInputStream stream = new ByteArrayInputStream(new byte[]{3, 4, 5, 6}, 1, 2);
        System.out.println(stream.read() + "/" + stream.available());
        stream.reset();
        System.out.println(stream.skip(1) + "/" + stream.read());
    }
}
