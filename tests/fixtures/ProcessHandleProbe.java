public class ProcessHandleProbe {
    public static void main(String[] args) throws Exception {
        ProcessHandle self = ProcessHandle.current();
        System.out.println(self.pid() > 0 && self.isAlive());
        System.out.println(self.equals(ProcessHandle.of(self.pid()).get()));
        System.out.println(ProcessHandle.of(Long.MAX_VALUE).isEmpty());
        try { self.destroy(); } catch (IllegalStateException expected) { System.out.println("self"); }
        Process p = new ProcessBuilder("cat", "-").start();
        try {
            ProcessHandle h = p.toHandle();
            System.out.println(h.pid() == p.pid());
            System.out.println(h.isAlive() && h.supportsNormalTermination() && p.supportsNormalTermination());
            System.out.println(h.toString().equals(Long.toString(h.pid())));
            System.out.println(h.equals(ProcessHandle.of(p.pid()).get()));
            System.out.println(h.hashCode() == p.toHandle().hashCode());
            System.out.println(h.compareTo(p.toHandle()));
            System.out.println(h.parent().get().equals(self));
            System.out.println(self.children().anyMatch(h::equals));
            System.out.println(self.descendants().anyMatch(h::equals));
            System.out.println(ProcessHandle.allProcesses().anyMatch(h::equals));
            System.out.println(p.children().count() + p.descendants().count());
            ProcessHandle.Info info = p.info();
            System.out.println(info.command().get().endsWith("cat"));
            System.out.println(info.commandLine().get().endsWith("cat -"));
            System.out.println(info.startInstant().isPresent());
            System.out.println(info.arguments().get()[0]);
            p.getOutputStream().close();
            System.out.println(p.waitFor());
            System.out.println(h.isAlive());
            System.out.println(h.info().command().isPresent());
            System.out.println(info.arguments().get()[0]);
            System.out.println(ProcessHandle.of(h.pid()).isPresent());
            System.out.println(h.destroyForcibly());
        } finally { p.destroyForcibly(); }
    }
}
