package org.javawc.management;

import java.rmi.dgc.VMID;
import java.rmi.server.ObjID;

public class OptionalJmxLeases {
    private static void check(boolean ok) {
        if (!ok) throw new AssertionError("lease lifecycle");
    }

    public static void main(String[] args) {
        long ttl = ConnectionLeases.MILLIS * 1_000_000L;
        long start = Long.MAX_VALUE - ttl / 2;
        ConnectionLeases leases = new ConnectionLeases();
        ObjID first = leases.open(start);
        ObjID abandoned = leases.open(start);
        ObjID[] ids = {first};
        VMID a = new VMID(), b = new VMID();
        leases.dirty(ids, Long.MIN_VALUE, a, start);
        leases.dirty(ids, 7, b, start);
        leases.clean(ids, 6, b, false, start);
        leases.clean(ids, 3, a, true, start);
        leases.dirty(ids, 2, a, start);
        check(leases.lookup(first, start) != null);
        leases.dirty(new ObjID[0], 8, b, start + ttl / 2);
        check(leases.sweep(start + ttl));
        check(leases.lookup(abandoned, start + ttl) == null);
        check(leases.lookup(first, start + ttl) != null);
        check(!leases.sweep(start + ttl + ttl / 2));
        leases.dirty(ids, 9, b, start + 2 * ttl);
        check(!leases.sweep(start + 2 * ttl));

        ObjID second = leases.open(0);
        ObjID[] other = {second};
        leases.dirty(other, 1, a, 0);
        leases.dirty(other, 1, b, 0);
        leases.clean(other, 2, a, true, 0);
        leases.dirty(other, 1, a, 0);
        leases.clean(other, 2, b, false, 0);
        check(leases.lookup(second, 0) == null);
        check(!leases.sweep(0));
        System.out.println("PASS JMX leases");
    }
}
