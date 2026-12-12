import java.util.concurrent.Future;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.FutureTask;

public class FutureVersionProbe {
    public static void main(String[] args) throws Exception {
        try {
            System.out.println(Class.forName("java.util.concurrent.Future$State").isEnum());
        } catch (ClassNotFoundException absent) {
            System.out.println("no enum");
        }
        for (Class<?> type : new Class<?>[] { Future.class, CompletableFuture.class, FutureTask.class }) {
            for (String name : new String[] { "state", "resultNow", "exceptionNow" }) {
                try {
                    System.out.println(type.getMethod(name).isDefault());
                } catch (NoSuchMethodException absent) {
                    System.out.println("absent");
                }
            }
        }
    }
}
