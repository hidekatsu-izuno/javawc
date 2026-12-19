import jakarta.servlet.jsp.JspTagException;
import jakarta.servlet.jsp.jstl.core.LoopTag;
import jakarta.servlet.jsp.jstl.core.LoopTagStatus;
import jakarta.servlet.jsp.jstl.core.LoopTagSupport;

public final class JstlLoopProbe extends LoopTagSupport {
    private int cursor;
    private int limit;

    protected void prepare() { cursor = 0; }
    protected boolean hasNext() { return cursor < limit; }
    protected Object next() { return "item" + cursor++; }

    void run(int limit, int from, int to, int stride) throws Exception {
        this.limit = limit;
        begin = from;
        beginSpecified = true;
        end = to;
        endSpecified = to != -1;
        step = stride;
        stepSpecified = stride != 1;
        validateBegin();
        if (endSpecified) validateEnd();
        validateStep();
        LoopTag tag = this;
        LoopTagStatus s = tag.getLoopStatus();
        System.out.println(s.getBegin() + "/" + s.getEnd() + "/" + s.getStep());
        int action = doStartTag();
        while (action != SKIP_BODY) {
            System.out.println(action + "/" + (tag.getLoopStatus() == s) + "/" +
                    tag.getCurrent() + "/" + s.getCurrent() + "/" + s.getIndex() +
                    "/" + s.getCount() + "/" + s.isFirst() + "/" + s.isLast());
            action = doAfterBody();
        }
        doFinally();
        System.out.println(cursor + "/" + s.getIndex() + "/" + s.getCount() + "/" + s.getCurrent());
        release();
        System.out.println((s != getLoopStatus()) + "/" + s.getBegin() + "/" + s.getEnd() + "/" + s.getStep());
    }

    public static void main(String[] args) throws Throwable {
        JstlLoopProbe t = new JstlLoopProbe();
        System.out.println(t.getDelims());
        t.run(0, 0, -1, 1);
        t.run(3, 0, -1, 1);
        t.run(9, 1, 6, 2);
        t.run(8, 2, 5, 3);
        t.run(2, 4, -1, 2);
        t.run(9, 5, 2, 2);
        t.run(4, 1, -1, 4);
        try { t.run(3, -1, 2, 1); } catch (JspTagException e) { System.out.println(e.getMessage()); }
        try { t.run(3, 0, -2, 1); } catch (JspTagException e) { System.out.println(e.getMessage()); }
        try { t.run(3, 0, 2, 0); } catch (JspTagException e) { System.out.println(e.getMessage()); }
        RuntimeException failure = new RuntimeException();
        try { t.doCatch(failure); } catch (RuntimeException e) { System.out.println(e == failure); }
    }
}
