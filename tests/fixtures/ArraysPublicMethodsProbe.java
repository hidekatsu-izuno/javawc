import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.Arrays;

public class ArraysPublicMethodsProbe {
    public static void main(String[] args) {
        Method[] methods = Arrays.class.getDeclaredMethods();
        String[] signatures = new String[methods.length];
        int size = 0;
        for (Method method : methods) {
            if (Modifier.isPublic(method.getModifiers())) {
                signatures[size++] = method.toString();
            }
        }
        Arrays.sort(signatures, 0, size);
        for (int i = 0; i < size; i++) System.out.println(signatures[i]);
    }
}
