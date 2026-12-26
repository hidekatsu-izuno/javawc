import javax.management.*;

public class JmxQueryProbe {
    public interface ItemMBean {
        int getCount();
        String getLabel();
        boolean isReady();
    }

    public static class Item implements ItemMBean {
        private final int count;
        private final String label;
        public Item(int n, String name) { count = n; label = name; }
        public int getCount() { return count; }
        public String getLabel() { return label; }
        public boolean isReady() { return count > 3; }
    }

    static class Bound extends QueryEval implements QueryExp {
        private final MBeanServer expected;
        int bindings;
        boolean fail;
        public void setMBeanServer(MBeanServer server) {
            bindings++;
            super.setMBeanServer(server);
        }
        Bound(MBeanServer s) { expected = s; }
        public boolean apply(ObjectName name) {
            if (fail) throw new AssertionError("fatal query");
            return getMBeanServer() == expected;
        }
    }

    public static void main(String[] args) throws Exception {
        MBeanServer s = MBeanServerFactory.newMBeanServer();
        ObjectName all = new ObjectName("warehouse:*");
        ObjectName a = new ObjectName("warehouse:id=a");
        ObjectName b = new ObjectName("warehouse:id=b");
        s.registerMBean(new Item(3, "aa-17"), a);
        s.registerMBean(new Item(7, "bb-42"), b);
        AttributeValueExp count = Query.attr("Count");
        AttributeValueExp label = Query.attr("Label");
        System.out.println(count.getAttributeName());
        System.out.println(Query.value("it's here").toString());
        System.out.println(Query.value("raw").getValue());
        System.out.println(s.queryNames(all, Query.gt(count, Query.value(5))).contains(b));
        // The first query publishes the server through QueryEval. A subsequent
        // attribute read must still use the registered application's contract.
        System.out.println(s.getAttribute(b, "Count"));
        System.out.println(s.queryMBeans(all, Query.between(count, Query.value(3), Query.value(6))).size());
        QueryExp range = Query.and(Query.geq(count, Query.value(3L)), Query.lt(count, Query.value(8)));
        System.out.println(s.queryNames(all, range).size());
        QueryExp ready = Query.eq(Query.attr("Ready"), Query.value(true));
        System.out.println(s.queryNames(all, Query.not(ready)).contains(a));
        System.out.println(s.queryNames(all, Query.match(label, Query.value("a*-[0-2]?"))).size());
        System.out.println(s.queryNames(all, Query.anySubString(label, Query.value("b-"))).contains(b));
        System.out.println(s.queryNames(all, Query.in(label, new ValueExp[] {
            Query.value("bb-42"), Query.value("absent")})).size());
        ValueExp total = Query.plus(Query.times(count, Query.value(2)), Query.value(1));
        System.out.println(total.toString());
        System.out.println(Query.times(total, Query.div(count, Query.value(2))).toString());
        System.out.println(Query.minus(count, Query.plus(count, Query.value(3))).toString());
        System.out.println(Query.div(Query.times(count, count), Query.minus(count, count)).toString());
        System.out.println(Query.plus(count, Query.times(count, count)).toString());
        ValueExp fifteen = Query.value(15);
        QueryExp matchesTotal = Query.eq(total, fifteen);
        java.util.Set<ObjectName> selected = s.queryNames(all, matchesTotal);
        System.out.println(selected.contains(b));
        System.out.println(s.queryNames(all, Query.leq(Query.div(Query.value(14.0), count), Query.value(2))).size());
        QueryExp missing = Query.eq(Query.attr("Missing"), Query.value(0));
        System.out.println(s.queryNames(all, missing).size());
        System.out.println(s.queryNames(all, Query.or(ready, missing)).size());
        System.out.println(s.queryNames(all, Query.eq(Query.classattr(), Query.value(Item.class.getName()))).size());
        AttributeValueExp qualified = Query.attr(Item.class.getName(), "Count");
        System.out.println(s.queryNames(all, Query.eq(qualified, Query.value(3))).size());
        System.out.println(s.queryNames(all, Query.isInstanceOf(Query.value(Item.class.getName()))).size());
        Bound bound = new Bound(s);
        System.out.println(s.queryNames(all, bound).size());
        System.out.println(QueryEval.getMBeanServer() == null);
        System.out.println(bound.bindings);
        bound.fail = true;
        try { s.queryNames(all, bound); }
        catch (AssertionError e) { System.out.println(e.getMessage()); }
        System.out.println(QueryEval.getMBeanServer() == null);
        bound.setMBeanServer(s);
        System.out.println(((StringValueExp)label.apply(a)).getValue());
        System.out.println(count.apply(b).toString());
        bound.setMBeanServer(null);
    }
}
