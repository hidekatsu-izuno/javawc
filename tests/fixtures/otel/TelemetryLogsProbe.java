import io.opentelemetry.api.*;
import io.opentelemetry.api.logs.*;
import io.opentelemetry.context.Context;
import java.time.Instant;
import java.util.concurrent.TimeUnit;

public final class TelemetryLogsProbe {
    public static void main(String[] args) {
        Logger logger = GlobalOpenTelemetry.get().getLogsBridge().loggerBuilder("service")
            .setInstrumentationVersion("1").setSchemaUrl("https://example.org/").build();
        Logger other = LoggerProvider.noop().get("other");
        System.out.println(logger == other);
        for (Severity level : Severity.values()) {
            System.out.println(level.name() + "/" + level.ordinal() + "/" + level.getSeverityNumber()
                + "/" + (Severity.valueOf(level.name()) == level) + "/" + logger.isEnabled(level)
                + "/" + other.isEnabled(level, Context.current()));
        }
        LogRecordBuilder event = logger.logRecordBuilder().setContext(Context.current())
            .setTimestamp(123L, TimeUnit.MILLISECONDS).setObservedTimestamp(Instant.EPOCH)
            .setSeverity(Severity.WARN).setSeverityText("warn").setBody("body")
            .setEventName("test").setAttribute("id", 42L).setAttribute("key", "v")
            .setAttribute("d", 3.5).setAttribute("b", true).setException(new Exception("example"));
        event.emit();
        System.out.println("emitted");
    }
}
