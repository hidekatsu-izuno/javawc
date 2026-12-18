import java.lang.reflect.Proxy;
import java.util.List;
import java.util.Map;
import java.util.SortedMap;
import java.util.Set;
import java.util.SortedSet;
import javax.management.*;
import javax.management.openmbean.*;

public class JmxClientProbe {
    public enum State { READY, WAITING }
    public interface Detail {
        State getState();
    }
    public interface Readable {
        Detail getDetail();
        Detail[] getDetails();
        State[] getStates();
        List<Detail> getHistory();
        List<State> getSequence();
        Set<State> getOptions();
        SortedSet<String> getTags();
        Set<String> getDuplicates();
        Map<State, Detail> getByState();
        SortedMap<String, Detail> getOrdered();
        Map<String, Detail> getConflicts();
        List<List<State>> getBatches();
        State[][] getMatrix();
        List<Map<State, Detail>> getSnapshots();
        Map<State, List<State>> getTransitions();
        String getName();
        int getCount();
        boolean isActive();
        String getMissing();
        String invalid();
    }

    public interface CounterMBean {
        int getCount();
        void setCount(int count);
        boolean isReady();
        int plus(int delta);
    }
    public static class Counter extends NotificationBroadcasterSupport implements CounterMBean {
        private int count;
        @ConstructorParameters({"count"})
        public Counter(int count) { this.count = count; }
        public int getCount() { return count; }
        public void setCount(int value) { count = value; }
        public boolean isReady() { return count > 0; }
        public int plus(int delta) { return count + delta; }
    }
    public @interface Label {
        @DescriptorKey("label") String value();
    }
    @MXBean public interface Flagged {}
    @MXBean(false) public interface HiddenMXBean {}
    public interface NormalMXBean {}
    interface PrivateMXBean {}

    private static Readable proxy(CompositeData data) {
        CompositeDataInvocationHandler handler = new CompositeDataInvocationHandler(data);
        System.out.println(handler.getCompositeData() == data);
        return (Readable) Proxy.newProxyInstance(Readable.class.getClassLoader(),
                new Class<?>[] {Readable.class}, handler);
    }

    public static void main(String[] args) throws Throwable {
        System.out.println(JMX.isMXBeanInterface(Flagged.class));
        System.out.println(JMX.isMXBeanInterface(HiddenMXBean.class));
        System.out.println(JMX.isMXBeanInterface(NormalMXBean.class));
        System.out.println(JMX.isMXBeanInterface(PrivateMXBean.class));
        System.out.println(JMX.isMXBeanInterface(Counter.class));
        System.out.println(Label.class.getMethod("value").getAnnotation(DescriptorKey.class).value());
        System.out.println(Counter.class.getConstructor(int.class)
                .getAnnotation(ConstructorParameters.class).value()[0]);
        System.out.println(JMX.class.getField("MXBEAN_FIELD").get(null));

        String[] fields = {"state"};
        CompositeType nested = new CompositeType("D", "D", fields, fields,
                new OpenType<?>[]{SimpleType.STRING});
        CompositeData detail = new CompositeDataSupport(nested, fields, new Object[]{"READY"});
        String[] columns = {"key", "value", "id"};
        CompositeType row = new CompositeType("row", "row", columns, columns,
                new OpenType<?>[]{SimpleType.STRING, nested, SimpleType.INTEGER});
        TabularType tableType = new TabularType("table", "table", row, new String[]{"id"});
        TabularDataSupport table = new TabularDataSupport(tableType);
        table.put(new CompositeDataSupport(row, columns, new Object[]{"WAITING", null, 1}));
        table.put(new CompositeDataSupport(row, columns, new Object[]{"READY", detail, 2}));
        TabularDataSupport conflicts = new TabularDataSupport(tableType);
        conflicts.put(new CompositeDataSupport(row, columns, new Object[]{"same", detail, 1}));
        conflicts.put(new CompositeDataSupport(row, columns, new Object[]{"same", detail, 2}));
        String[][] matrix = {{"WAITING", null}, {}, {"READY"}};
        ArrayType<?> grid = new ArrayType<>(2, SimpleType.STRING);
        String[] pair = {"key", "value"};
        CompositeType transition = new CompositeType("transition", "transition", pair, pair,
                new OpenType<?>[]{SimpleType.STRING, new ArrayType<>(1, SimpleType.STRING)});
        TabularType transitionType = new TabularType("edges", "edges", transition, new String[]{"key"});
        TabularDataSupport transitions = new TabularDataSupport(transitionType);
        transitions.put(new CompositeDataSupport(transition, pair, new Object[]{"READY", matrix[0]}));
        transitions.put(new CompositeDataSupport(transition, pair, new Object[]{"WAITING", matrix[2]}));
        String[] keys = {"Name", "count", "active", "detail", "details", "states",
                "history", "sequence", "options", "tags", "duplicates", "byState", "ordered", "conflicts",
                "batches", "matrix", "snapshots", "transitions"};
        ArrayType<?> strings = new ArrayType<>(1, SimpleType.STRING);
        CompositeType type = new CompositeType("T", "T", keys, keys,
                new OpenType<?>[]{SimpleType.STRING, SimpleType.INTEGER, SimpleType.BOOLEAN, nested,
                        new ArrayType<>(1, nested), strings, new ArrayType<>(1, nested),
                        strings, strings, strings, strings, tableType, tableType, tableType,
                        grid, grid, new ArrayType<>(1, tableType), transitionType});
        CompositeData data = new CompositeDataSupport(type, keys, new Object[]{"item", 7, true, detail,
                new CompositeData[]{detail, null}, new String[]{"WAITING", null, "READY"},
                new CompositeData[]{detail, null}, new String[]{"WAITING", null, "WAITING"},
                new String[]{"READY", "WAITING"}, new String[]{"beta", "alpha"}, new String[]{"x", "x"},
                table, table, conflicts, matrix, matrix, new TabularData[]{table, null}, transitions});
        Readable item = proxy(data);
        System.out.println(item.getName() + ":" + item.getCount() + ":" + item.isActive());
        System.out.println(item.getDetail().getState() == State.READY);
        Detail[] details = item.getDetails();
        State[] states = item.getStates();
        System.out.println(details[0].getState() == State.READY && details[1] == null);
        System.out.println(states[0] == State.WAITING && states[1] == null && states[2] == State.READY);
        List<Detail> history = item.getHistory();
        System.out.println(history.get(0).getState() == State.READY && history.get(1) == null);
        List<State> sequence = item.getSequence();
        System.out.println(sequence.getClass().getName() + "/" + sequence.size() + "/"
                + (sequence.get(0) == State.WAITING && sequence.get(1) == null && sequence.get(2) == State.WAITING));
        Set<State> options = item.getOptions();
        System.out.println(options.getClass().getName() + "/" + options.contains(State.READY));
        SortedSet<String> tags = item.getTags();
        System.out.println(tags.getClass().getName() + "/" + tags.first() + "/" + tags.last());
        try {
            Proxy.getInvocationHandler(item).invoke(item, Readable.class.getMethod("getDuplicates"), null);
            throw new AssertionError("duplicate set entry");
        } catch (java.io.InvalidObjectException expected) {
            System.out.println(expected.getMessage());
        }
        Map<State, Detail> byState = item.getByState();
        System.out.println(byState.getClass().getName() + "/" + byState.keySet().iterator().next()
                + "/" + byState.get(State.READY).getState() + "/" + byState.containsKey(State.WAITING)
                + "/" + (byState.get(State.WAITING) == null));
        SortedMap<String, Detail> ordered = item.getOrdered();
        System.out.println(ordered.getClass().getName() + "/" + ordered.firstKey() + "/" + ordered.lastKey());
        try {
            Proxy.getInvocationHandler(item).invoke(item, Readable.class.getMethod("getConflicts"), null);
            throw new AssertionError("duplicate map key");
        } catch (java.io.InvalidObjectException expected) {
            System.out.println(expected.getMessage());
        }
        List<List<State>> batches = item.getBatches();
        System.out.println(batches.get(0).get(0) == State.WAITING && batches.get(0).get(1) == null
                && batches.get(1).isEmpty() && batches.get(2).get(0) == State.READY);
        State[][] converted = item.getMatrix();
        System.out.println(converted[0][0] == State.WAITING && converted[0][1] == null
                && converted[1].length == 0 && converted[2][0] == State.READY);
        List<Map<State, Detail>> snapshots = item.getSnapshots();
        System.out.println(snapshots.get(0).get(State.READY).getState() == State.READY && snapshots.get(1) == null);
        Map<State, List<State>> edges = item.getTransitions();
        System.out.println(edges.get(State.READY).get(0) == State.WAITING
                && edges.get(State.WAITING).get(0) == State.READY);
        System.out.println(item.equals(proxy(data)));
        System.out.println(item.hashCode() == data.hashCode() + 0x43444948);
        System.out.println(item.toString().startsWith("Proxy["));
        try { item.invalid(); } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { item.getMissing(); } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { new CompositeDataInvocationHandler(null); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }

        MBeanServer server = MBeanServerFactory.newMBeanServer();
        ObjectName name = new ObjectName("test:type=Counter");
        server.registerMBean(new Counter(4), name);
        CounterMBean bean = JMX.newMBeanProxy(server, name, CounterMBean.class);
        System.out.println(bean.getCount());
        bean.setCount(9);
        System.out.println(bean.getCount() + ":" + bean.isReady() + ":" + bean.plus(3));
        MBeanServerInvocationHandler handler = (MBeanServerInvocationHandler) Proxy.getInvocationHandler(bean);
        System.out.println(handler.getMBeanServerConnection() == server);
        System.out.println(handler.getObjectName().equals(name) + ":" + handler.isMXBean());
        System.out.println(bean.equals(MBeanServerInvocationHandler.newProxyInstance(server, name,
                CounterMBean.class, false)));
        CounterMBean mx = JMX.newMXBeanProxy(server, name, CounterMBean.class, true);
        System.out.println(((MBeanServerInvocationHandler) Proxy.getInvocationHandler(mx)).isMXBean());
        System.out.println(((NotificationEmitter) mx).getNotificationInfo().length);
        server.unregisterMBean(name);
    }
}
