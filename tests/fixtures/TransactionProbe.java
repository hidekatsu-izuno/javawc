import jakarta.transaction.*;
import javax.naming.InitialContext;
import javax.transaction.xa.*;

// Run in javawc with the built-in local coordinator and no external JNDI provider.
public class TransactionProbe {
    static int events;

    static final class Listener implements Synchronization {
        final int id;
        Listener(int id) { this.id = id; }
        public void beforeCompletion() {
            if (id == 5) throw new RuntimeException("veto");
            events = events * 10 + id;
        }
        public void afterCompletion(int status) {
            events = events * 10 + (status == Status.STATUS_COMMITTED ? id + 2 : 9);
        }
    }

    static final class Resource implements XAResource {
        Xid branch;
        int flags;
        int outcome;
        int error;
        boolean failEnd;
        boolean forgotten;
        Transaction transaction;

        void verifyStatus(int expected) {
            if (transaction == null) return;
            try { check(transaction.getStatus() == expected); }
            catch (SystemException e) { throw new AssertionError(e); }
        }
        public void start(Xid xid, int flags) {
            check(xid.getFormatId() != -1 && xid.getGlobalTransactionId().length > 0);
            check(xid.getBranchQualifier().length > 0);
            if (flags == TMNOFLAGS) branch = xid;
            else check(branch == xid);
            this.flags = flags;
        }
        public void end(Xid xid, int flags) throws XAException {
            if (failEnd) throw new XAException(XAException.XAER_RMERR);
            check(xid == branch);
            this.flags = flags;
        }
        public void commit(Xid xid, boolean onePhase) throws XAException {
            verifyStatus(Status.STATUS_COMMITTING);
            if (error != 0) throw new XAException(error);
            check(xid == branch && onePhase && flags == TMSUCCESS);
            outcome = 1;
        }
        public void rollback(Xid xid) {
            verifyStatus(Status.STATUS_ROLLING_BACK);
            check(xid == branch);
            outcome = -1;
        }
        public void forget(Xid xid) {
            check(xid == branch && !forgotten);
            forgotten = true;
        }
        public int prepare(Xid xid) { throw new AssertionError(); }
        public Xid[] recover(int flags) { return new Xid[0]; }
        public boolean isSameRM(XAResource resource) { return resource == this; }
        public int getTransactionTimeout() { return 0; }
        public boolean setTransactionTimeout(int seconds) { return false; }
    }

    static final class Observer implements Synchronization {
        int status = -1;
        public void beforeCompletion() {}
        public void afterCompletion(int status) { this.status = status; }
    }

    static void completion(TransactionManager manager, int code, boolean failEnd,
            int expected, boolean heuristic) throws Exception {
        manager.begin();
        Resource resource = new Resource();
        resource.error = code;
        resource.failEnd = failEnd;
        Transaction tx = manager.getTransaction();
        resource.transaction = tx;
        Observer observer = new Observer();
        tx.registerSynchronization(observer);
        check(tx.enlistResource(resource));
        try {
            manager.commit();
            check(expected == Status.STATUS_COMMITTED);
        } catch (HeuristicRollbackException e) {
            check(code == XAException.XA_HEURRB);
        } catch (HeuristicMixedException e) {
            check(code == XAException.XA_HEURMIX);
        } catch (RollbackException e) {
            check(failEnd || (code >= XAException.XA_RBBASE && code <= XAException.XA_RBEND));
        } catch (SystemException e) {
            check(code == XAException.XAER_RMERR || code == XAException.XA_HEURHAZ);
        }
        check(observer.status == expected && tx.getStatus() == expected);
        check(manager.getTransaction() == null && resource.forgotten == heuristic);
        if (failEnd) check(resource.outcome == -1);
    }

    static void check(boolean value) {
        if (!value) throw new AssertionError();
    }

    public static void main(String[] args) throws Exception {
        InitialContext ctx = new InitialContext();
        UserTransaction user = (UserTransaction) ctx.lookup("java:comp/UserTransaction");
        TransactionManager manager = (TransactionManager) ctx.lookup("java:comp/TransactionManager");
        TransactionSynchronizationRegistry registry = (TransactionSynchronizationRegistry)
            ctx.lookup("java:comp/TransactionSynchronizationRegistry");
        check(user.getStatus() == Status.STATUS_NO_TRANSACTION);
        check(new SystemException(42).errorCode == 42);
        try { user.setTransactionTimeout(-1); throw new AssertionError(); }
        catch (SystemException expected) {}
        user.setTransactionTimeout(0);
        user.begin();
        try { user.begin(); throw new AssertionError(); }
        catch (NotSupportedException expected) {}
        Object key = registry.getTransactionKey();
        registry.putResource("a", "v");
        Transaction tx = manager.suspend();
        check(registry.getTransactionKey() == null);
        user.begin();
        check(registry.getResource("a") == null);
        user.rollback();
        manager.resume(tx);
        check(registry.getTransactionKey() == key);
        check("v".equals(registry.getResource("a")));
        tx.registerSynchronization(new Listener(1));
        registry.registerInterposedSynchronization(new Listener(2));
        user.commit();
        check(events == 1243 && tx.getStatus() == Status.STATUS_COMMITTED);
        user.begin();
        registry.setRollbackOnly();
        check(registry.getRollbackOnly());
        try { manager.commit(); throw new AssertionError(); }
        catch (RollbackException expected) {}
        user.begin();
        manager.getTransaction().registerSynchronization(new Listener(5));
        try { user.commit(); throw new AssertionError(); }
        catch (RollbackException expected) {}
        check(events == 12439 && manager.getTransaction() == null);
        user.begin();
        tx = manager.getTransaction();
        Resource resource = new Resource();
        check(tx.enlistResource(resource) && resource.flags == XAResource.TMNOFLAGS);
        check(!tx.enlistResource(new Resource()));
        check(tx.delistResource(resource, XAResource.TMSUSPEND));
        check(tx.enlistResource(resource) && resource.flags == XAResource.TMRESUME);
        check(tx.delistResource(resource, XAResource.TMSUCCESS));
        check(tx.enlistResource(resource) && resource.flags == XAResource.TMJOIN);
        user.commit();
        check(resource.outcome == 1);
        user.begin();
        tx = manager.getTransaction();
        check(tx.enlistResource(resource));
        check(tx.delistResource(resource, XAResource.TMFAIL));
        try { user.commit(); throw new AssertionError(); }
        catch (RollbackException expected) {}
        check(resource.outcome == -1);
        completion(manager, 0, false, Status.STATUS_COMMITTED, false);
        completion(manager, 0, true, Status.STATUS_ROLLEDBACK, false);
        completion(manager, XAException.XA_RBROLLBACK, false, Status.STATUS_ROLLEDBACK, false);
        completion(manager, XAException.XA_RBTRANSIENT, false, Status.STATUS_ROLLEDBACK, false);
        completion(manager, XAException.XA_HEURRB, false, Status.STATUS_ROLLEDBACK, true);
        completion(manager, XAException.XA_HEURMIX, false, Status.STATUS_UNKNOWN, true);
        completion(manager, XAException.XA_HEURCOM, false, Status.STATUS_COMMITTED, true);
        completion(manager, XAException.XA_HEURHAZ, false, Status.STATUS_UNKNOWN, true);
        completion(manager, XAException.XAER_RMERR, false, Status.STATUS_UNKNOWN, false);
        System.out.println("transactions ok");
    }
}
