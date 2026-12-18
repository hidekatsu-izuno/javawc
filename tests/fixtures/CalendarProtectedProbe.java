import java.util.*;

public class CalendarProtectedProbe extends GregorianCalendar {
    int times, computations, completions;
    CalendarProtectedProbe() {
        super(TimeZone.getTimeZone("UTC"), Locale.US);
        times = computations = completions = 0;
    }
    protected void computeTime() { times++; super.computeTime(); }
    protected void computeFields() { computations++; super.computeFields(); }
    protected void complete() { completions++; super.complete(); }

    void snapshot() {
        System.out.println(time + "/" + isTimeSet + "/" + areFieldsSet + "/"
            + Arrays.toString(fields) + "/" + Arrays.toString(isSet));
    }
    void showCalls() {
        System.out.println(times + "/" + computations + "/" + completions);
    }
    void verify() {
        setTimeInMillis(0);
        clear();
        set(2020, 13, 32);
        snapshot();
        System.out.println(internalGet(MONTH) + "/" + internalGet(DAY_OF_MONTH));
        showCalls();
        System.out.println(getTimeInMillis());
        snapshot();
        showCalls();
        complete();
        snapshot();
        showCalls();
        System.out.println(get(DAY_OF_YEAR));
        showCalls();
        int[] retained = fields;
        boolean[] flags = isSet;
        clear();
        computeFields();
        snapshot();
        clear();
        set(1999, 5, 1);
        computeTime();
        snapshot();
        complete();
        snapshot();
        System.out.println((retained == fields) + "/" + (flags == isSet));
        CalendarProtectedProbe copy = (CalendarProtectedProbe) clone();
        copy.clear(MONTH);
        System.out.println((copy.fields == fields) + "/" + (copy.isSet == isSet)
            + "/" + copy.internalGet(MONTH) + "/" + internalGet(MONTH));
        clear();
        set(2001, 11, 20);
        fields[YEAR] = 2005;
        System.out.println(getTimeInMillis());
        time = 0;
        isTimeSet = true;
        areFieldsSet = false;
        System.out.println(get(YEAR) + "/" + get(MONTH) + "/" + get(DAY_OF_MONTH));
        setLenient(false);
        set(MONTH, 15);
        System.out.println(internalGet(MONTH));
        try { complete(); throw new AssertionError(); }
        catch (IllegalArgumentException expected) { System.out.println("invalid"); }
        try { internalGet(17); throw new AssertionError(); }
        catch (ArrayIndexOutOfBoundsException expected) { System.out.println("bounds"); }
    }

    static class Custom extends Calendar {
        protected void computeTime() { time = fields[YEAR] * 1000L; }
        protected void computeFields() { fields[YEAR] = (int)(time / 1000L); }
        public void add(int field, int value) { set(field, get(field) + value); }
        public void roll(int field, boolean up) { add(field, up ? 1 : -1); }
        public int getMinimum(int field) { return 0; }
        public int getMaximum(int field) { return 9999; }
        public int getGreatestMinimum(int field) { return 0; }
        public int getLeastMaximum(int field) { return 9999; }
    }
    public static void main(String[] args) {
        new CalendarProtectedProbe().verify();
        Calendar custom = new Custom();
        custom.set(YEAR, 23);
        System.out.println(custom.getTimeInMillis());
        custom.setTimeInMillis(12000);
        System.out.println(custom.get(YEAR));
    }
}
