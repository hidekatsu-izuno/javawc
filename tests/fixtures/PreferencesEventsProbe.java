import java.util.prefs.*;

public class PreferencesEventsProbe implements NodeChangeListener, PreferenceChangeListener {
    static volatile int count;
    static String trace = "";
    static Preferences parent;
    static Thread caller, dispatcher;
    static boolean singleDaemon = true;
    static boolean inCallback;
    static boolean recursive;

    private static void record(String text) {
        Thread thread = Thread.currentThread();
        if (dispatcher == null) dispatcher = thread;
        singleDaemon &= thread != caller && thread == dispatcher && thread.isDaemon();
        trace += text + ";";
        count++;
    }
    public void childAdded(NodeChangeEvent event) {
        record("add:" + (event.getParent() == parent) + ":" + event.getChild().name());
    }
    public void childRemoved(NodeChangeEvent event) {
        record("remove:" + (event.getSource() == parent) + ":" + event.getChild().name());
    }
    public void preferenceChange(PreferenceChangeEvent event) {
        recursive |= inCallback;
        inCallback = true;
        if ("cascade".equals(event.getKey())) parent.put("followup", "2");
        record("put:" + (event.getNode() == parent && event.getSource() == parent)
                + ":" + event.getKey() + ":" + event.getNewValue());
        inCallback = false;
    }

    // Listener removal uses reference equality, even for listeners that compare equal.
    public boolean equals(Object other) { return other instanceof PreferencesEventsProbe; }
    public int hashCode() { return 1; }

    private static void await(int expected) throws Exception {
        for (int i = 0; i < 1000 && count < expected; i++) Thread.sleep(2);
        if (count != expected) throw new AssertionError(trace);
    }

    public static void main(String[] args) throws Exception {
        caller = Thread.currentThread();
        parent = Preferences.userRoot().node("events");
        PreferencesEventsProbe listener = new PreferencesEventsProbe();
        parent.addNodeChangeListener(listener);
        parent.addPreferenceChangeListener(listener);
        parent.addPreferenceChangeListener(listener);
        Preferences child = parent.node("child");
        await(1);
        System.out.println(child == parent.node("child"));
        parent.put("color", "green");
        await(3);
        parent.removePreferenceChangeListener(listener);
        try {
            parent.removePreferenceChangeListener(new PreferencesEventsProbe());
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("unknown listener");
        }
        parent.put("color", "blue");
        await(4);
        parent.remove("color");
        await(5);
        child.removeNode();
        await(6);
        parent.put("cascade", "1");
        await(8);
        System.out.println("single dispatcher=" + singleDaemon + ", recursive=" + recursive);
        parent.removeNodeChangeListener(listener);
        parent.removePreferenceChangeListener(listener);
        try {
            parent.addNodeChangeListener(null);
        } catch (NullPointerException expected) {
            System.out.println("null listener");
        }
        System.out.println(trace);
        NodeChangeEvent event = new NodeChangeEvent(parent, child);
        System.out.println(event.getParent() == parent && event.getChild() == child);
        PreferenceChangeEvent change = new PreferenceChangeEvent(parent, "key", null);
        System.out.println(change.getKey() + ":" + change.getNewValue());
        try {
            new PreferenceChangeEvent(null, "k", "v");
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        parent.removeNode();
    }
}
