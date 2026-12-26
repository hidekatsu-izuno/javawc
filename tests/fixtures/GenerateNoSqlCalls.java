import jakarta.nosql.*;
import java.lang.reflect.Method;
import java.util.*;
import java.util.stream.Stream;

// Generate concrete implementations with erased signatures. Each call records
// the selected overload and returns the next stage without executing a query.
public class GenerateNoSqlCalls {
    public static void main(String[] args) {
        implement(Template.class);
        for (Class<?> type : QueryMapper.class.getDeclaredClasses()) implement(type);
    }

    static void implement(Class<?> type) {
        System.out.println("@SuppressWarnings({\"unchecked\", \"rawtypes\"}) class Recording"
                + type.getSimpleName() + " implements " + type.getCanonicalName() + " {");
        for (Method method : type.getMethods()) {
            Class<?> result = method.getReturnType();
            System.out.print("public " + result.getCanonicalName() + " " + method.getName() + "(");
            StringJoiner params = new StringJoiner(", ");
            StringJoiner args = new StringJoiner(", ");
            int i = 0;
            for (Class<?> parameter : method.getParameterTypes()) {
                params.add(parameter.getCanonicalName() + " a" + i);
                args.add("a" + i++);
            }
            System.out.println(params + ") {");
            System.out.println("System.out.println(\"" + method
                    + " \" + java.util.Arrays.toString(new Object[]{" + args + "}));");
            if (result != void.class) {
                String expression;
                if (result == Object.class || result == Iterable.class) expression = "a0";
                else if (result == List.class) expression = "java.util.List.of(\"list\")";
                else if (result == Optional.class) expression = "java.util.Optional.of(\"single\")";
                else if (result == Stream.class) expression = "java.util.stream.Stream.of(\"stream\")";
                else expression = "new Recording" + result.getSimpleName() + "()";
                System.out.println("return " + expression + ";");
            }
            System.out.println("}");
        }
        System.out.println("}");
    }
}
