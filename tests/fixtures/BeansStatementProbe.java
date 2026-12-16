import java.beans.ExceptionListener;
import java.beans.Expression;
import java.beans.Statement;

public class BeansStatementProbe {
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
        System.out.println(new Expression("abc", "substring", new Object[] {1}));
        ExceptionListener listener = e -> System.out.println(e.getClass().getName());
        for (Statement action : new Statement[] {
            new Statement(counter, "fail", null),
            new Statement(counter, "absent", null),
            new Statement(null, "run", null),
            new Statement(counter, null, null)}) {
            try { action.execute(); throw new AssertionError(); }
            catch (Exception expected) { listener.exceptionThrown(expected); }
        }
    }
}
