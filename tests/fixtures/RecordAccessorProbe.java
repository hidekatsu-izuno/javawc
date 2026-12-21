import java.lang.reflect.Method;
import java.lang.reflect.RecordComponent;

// No Class.getMethod or getDeclaredMethods lookup should be needed to make
// RecordComponent.getAccessor() invocable.
public class RecordAccessorProbe {
    interface Named { Object name(); }
    public record Row(String name, long count) implements Named {
        @Override public String name() { return "override-" + name; }
        public String name(int n) { return "wrong"; }
    }

    public static void main(String[] args) throws Exception {
        Row row = new Row("test", 42);
        for (RecordComponent component : Row.class.getRecordComponents()) {
            Method accessor = component.getAccessor();
            if (accessor.getDeclaringClass() != Row.class || accessor.getParameterCount() != 0
                    || accessor.isBridge() || accessor.getReturnType() != component.getType())
                throw new AssertionError(accessor);
            System.out.println(accessor.getName() + "=" + accessor.invoke(row));
        }
    }
}
