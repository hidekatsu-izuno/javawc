package app;

import lib.Api;

class Derived extends Api {
    int inherited() { return allowed(); }
}

public class MemberAccessProbe {
    static void report(IllegalAccessError failure) {
        System.out.println(failure + " cause=" + failure.getCause());
    }

    public static void main(String[] args) {
        Api api = new Api();
        try { System.out.println(Api.hidden); } catch (IllegalAccessError e) { report(e); }
        try { api.local = 2; } catch (IllegalAccessError e) { report(e); }
        try { Api.parse(0, null); } catch (IllegalAccessError e) { report(e); }
        try { api.secret(); } catch (IllegalAccessError e) { report(e); }
        try { new Api(1); } catch (IllegalAccessError e) { report(e); }
        try { Api.total = 4; } catch (IllegalAccessError e) { report(e); }
        try { api.index = 5; } catch (IllegalAccessError e) { report(e); }
        System.out.println(Api.total + ":" + api.index);
        // A subclass can still call a protected method inherited from Api.
        System.out.println(new Derived().inherited());
        LegacyWrites.run();
        ModernWrites.run();
    }
}
