// Run with tools/low-load java tools/ZoneRecurrence.java src/runtime_data/zone-recurrence.txt
// TZif and Java use different boundaries for explicit and recurring transitions.
import java.nio.file.*;
import java.time.*;
import java.time.zone.*;
import java.util.*;

class ZoneRecurrence {
    public static void main(String[] args) throws Exception {
        var groups = new TreeMap<String, List<String>>();
        for (String id : new TreeSet<>(ZoneId.getAvailableZoneIds())) {
            ZoneRules zone = ZoneId.of(id).getRules();
            var history = zone.getTransitions();
            var line = new StringBuilder();
            line.append(history.isEmpty() ? Long.MIN_VALUE : history.getLast().toEpochSecond());
            for (var r : zone.getTransitionRules()) {
                line.append(' ').append(r.getMonth().getValue()).append(',')
                    .append(r.getDayOfMonthIndicator()).append(',')
                    .append(r.getDayOfWeek() == null ? 0 : r.getDayOfWeek().getValue()).append(',')
                    .append(r.getTimeDefinition().ordinal()).append(',')
                    .append(r.isMidnightEndOfDay() ? 1 : 0).append(',')
                    .append(r.getLocalTime().toSecondOfDay()).append(',')
                    .append(r.getStandardOffset().getTotalSeconds()).append(',')
                    .append(r.getOffsetBefore().getTotalSeconds()).append(',')
                    .append(r.getOffsetAfter().getTotalSeconds());
            }
            groups.computeIfAbsent(line.toString(), k -> new ArrayList<>()).add(id);
        }
        try (var out = Files.newBufferedWriter(Path.of(args[0]))) {
            for (var e : groups.entrySet()) {
                out.write(e.getKey() + "|" + String.join(" ", e.getValue()) + "\n");
            }
        }
    }
}
