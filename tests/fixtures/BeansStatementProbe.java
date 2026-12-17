import java.beans.ExceptionListener;
import java.beans.Expression;
import java.beans.Statement;

public class BeansStatementProbe {
    private static boolean initialized;
    public static class Lazy {
        static { initialized = true; }
    }
    public static class Factory {
        public static String newInstance() { return "factory"; }
        public static String newInstance(String value) { return "factory:" + value; }
    }
    public interface Source<T> { T value(); }
    public static class Overloads implements Source<String> {
        final String constructor;
        public Overloads(Object x) { constructor = "object"; }
        public Overloads(CharSequence x) { constructor = "sequence"; }
        public String value() { return constructor; }
        public String text(Object x) { return "object"; }
        public String text(CharSequence x) { return "sequence"; }
        public String number(Number n) { return "number"; }
        public String number(int n) { return "int"; }
        public String boxed(Integer n) { return "Integer"; }
        public String boxed(int n) { return "int"; }
        public String cross(Object x, String y) { return "right"; }
        public String cross(String x, Object y) { return "left"; }
        public String pair(Object x, Object y) { return "objects"; }
        public String pair(CharSequence x, Number y) { return "specific"; }
    }

    static void overloads() throws Exception {
        Object target = new Expression(Overloads.class, "new", new Object[]{"input"}).getValue();
        for (Expression expression : new Expression[]{
                new Expression(target, "value", null),
                new Expression(target, "text", new Object[]{"input"}),
                new Expression(target, "number", new Object[]{7}),
                new Expression(target, "pair", new Object[]{"input", 7}),
                new Expression(target, "pair", new Object[]{null, 7}),
                new Expression(target, "text", new Object[]{null}),
                new Expression(target, "boxed", new Object[]{7}),
                new Expression(target, "cross", new Object[]{"a", "b"})}) {
            try {
                System.out.println(expression.getMethodName() + "=" + expression.getValue());
            } catch (NoSuchMethodException e) {
                System.out.println(expression.getMethodName() + "=ambiguous");
            }
        }
    }
    public static class Variable {
        final String label;
        public Variable(String prefix, int... values) { label = prefix + values.length; }
        public String toString() { return label; }
        public String count(String prefix, int... values) { return prefix + values.length; }
        public String items(String... values) { return values == null ? "null" : "size=" + values.length; }
        public String prefer(Object value) { return "object"; }
        public String prefer(String... values) { return "strings"; }
        public String fixed(String value) { return "fixed"; }
        public String fixed(String... values) { return "varargs"; }
        public String clash(Number... values) { return "numbers"; }
        public String clash(CharSequence... values) { return "text"; }
    }

    static void variableArguments() throws Exception {
        Variable target = new Variable("target");
        for (Expression expression : new Expression[]{
                new Expression(target, "items", null),
                new Expression(target, "items", new Object[]{null}),
                new Expression(target, "items", new Object[]{new String[]{"a", "b"}}),
                new Expression(target, "items", new Object[]{"a", "b"}),
                new Expression(target, "items", new Object[]{42}),
                new Expression(target, "count", new Object[]{"n=", new int[]{2, 3}}),
                new Expression(target, "count", new Object[]{"n="}),
                new Expression(target, "count", new Object[]{"n=", 2}),
                new Expression(target, "count", new Object[]{"n=", 2, 3}),
                new Expression(target, "count", new Object[]{"n=", 2L}),
                new Expression(target, "prefer", new Object[]{"a"}),
                new Expression(target, "prefer", new Object[]{new String[]{"a"}}),
                new Expression(target, "fixed", new Object[]{"a"}),
                new Expression(target, "clash", null),
                new Expression(Variable.class, "new", new Object[]{"ctor=", new int[]{1}}),
                new Expression(Variable.class, "new", new Object[]{"ctor=", 1, 2})}) {
            try {
                System.out.println(expression.getMethodName() + "=" + expression.getValue());
            } catch (NoSuchMethodException | IllegalArgumentException e) {
                System.out.println(expression.getMethodName() + "=" + e.getClass().getName());
            }
        }
    }

    public static class Counter {
        private int value;
        public Counter(int initial) { value = initial; }
        public int add(int increment) { value += increment; return value; }
        public String pick(Object value) { return "object"; }
        public String pick(String value) { return "string"; }
        public static String echo(String value) { return "echo:" + value; }
        public void fail() { throw new IllegalStateException("expected"); }
    }

    public static void main(String[] args) throws Exception {
        overloads();
        variableArguments();
        for (String name : new String[] {"int", "void", "boolean", "[I", Lazy.class.getName()}) {
            Class<?> type = (Class<?>) new Expression(Class.class, "forName", new Object[] {name}).getValue();
            System.out.println(type.getName() + ":" + initialized);
        }
        System.out.println(new Expression(Lazy.class, "new", null).getValue() instanceof Lazy);
        System.out.println(initialized);
        Expression factory = new Expression(Factory.class, "new", null);
        System.out.println(factory.getValue() + ":" + factory.getMethodName());
        System.out.println(new Expression(Factory.class, "new", new Object[] {"arg"}).getValue());
        Counter counter = new Counter(5);
        Object[] values = {2};
        Statement statement = new Statement(counter, "add", values);
        values[0] = 100;
        statement.getArguments()[0] = 200;
        statement.execute();
        System.out.println(statement.getMethodName() + ":" + (statement.getTarget() == counter) + ":" + counter.value);
        Expression expression = new Expression(counter, "add", new Object[] {3});
        System.out.println(expression.getValue() + ":" + expression.getValue());
        expression.execute();
        System.out.println(expression.getValue());
        expression.setValue(null);
        System.out.println(expression.getValue() + ":" + counter.value);
        Expression bound = new Expression("previous", counter, "add", new Object[] {1});
        System.out.println(bound.getValue());
        bound.execute();
        System.out.println(bound.getValue());
        System.out.println(new Expression(counter, "pick", new Object[] {"s"}).getValue());
        System.out.println(new Expression(Counter.class, "echo", new Object[] {"xyz"}).getValue());
        Counter created = (Counter) new Expression(Counter.class, "new", new Object[] {8}).getValue();
        System.out.println(created.value);
        System.out.println(new Expression(Character.class, "new", new Object[] {"hello"}).getValue());
        int[] array = (int[])new Expression(int[].class, "new", new Object[] {6, 7}).getValue();
        System.out.println(array[0] + ":" + array[1]);
        new Statement(array, "set", new Object[] {1, 42}).execute();
        System.out.println(new Expression(array, "get", new Object[] {1}).getValue());
        System.out.println(new Statement("abc", "trim", null));
        System.out.println(new Statement(counter, "describe", new Object[] {
            new int[0][], new String[0], new Counter[0], null, "string"
        }));
        System.out.println(new Expression(array, counter, "describe", null));
        System.out.println(new Expression("abc", "substring", new Object[] {1}));
        ExceptionListener listener = e -> System.out.println(e.getClass().getName());
        for (Statement action : new Statement[] {
            new Statement(Class.class, "forName", null),
            new Statement(Class.class, "forName", new Object[] {42}),
            new Statement(Class.class, "forName", new Object[] {"unknown.Missing"}),
            new Statement(counter, "fail", null),
            new Statement(counter, "absent", null),
            new Statement(null, "run", null),
            new Statement(counter, null, null)}) {
            try { action.execute(); throw new AssertionError(); }
            catch (Exception expected) { listener.exceptionThrown(expected); }
        }
    }
}
