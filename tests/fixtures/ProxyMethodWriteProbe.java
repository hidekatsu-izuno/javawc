import java.lang.reflect.*;

public class ProxyMethodWriteProbe {
    interface Task { String first(); String second(); }
    public static void main(String[] args) throws Exception {
        Task task = (Task)Proxy.newProxyInstance(Task.class.getClassLoader(),
                new Class<?>[]{Task.class}, (proxy, method, values) -> method.getName());
        for (Field field : task.getClass().getDeclaredFields()) {
            if (field.getType() != Method.class) continue;
            field.setAccessible(true);
            Method old = (Method)field.get(null);
            if (!old.getName().equals("first")) continue;
            try {
                field.set(null, Task.class.getMethod("second"));
                try { System.out.println("changed " + task.first()); }
                finally { field.set(null, old); }
            } catch (IllegalAccessException e) {
                System.out.println("read-only " + task.first());
            }
            System.out.println("restored " + task.first());
            return;
        }
        throw new AssertionError("missing method field");
    }
}
