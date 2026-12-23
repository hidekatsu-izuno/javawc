//! Container error reports and synchronous dispatch to configured error pages.

use hyper::{Method, StatusCode, Version, header};
use javawc::wasm::archive_runtime::{self as abi, Import};
use wasmtime::{Caller, Linker};

use super::{Exchange, GuestArray, Host, active, string};

pub(super) struct Report {
    status: StatusCode,
    message: String,
    source: ReportSource,
}

enum ReportSource {
    SendError,
    Dispatch,
    FailedPage,
    Exception,
}

pub(super) struct Dispatch {
    report: Report,
    included: bool,
    exception_page: bool,
    missing_page: bool,
    uri: String,
    query: Option<String>,
    servlet: String,
}

pub(super) fn missing_resource(uri: &str) -> String {
    format!("The requested resource [{uri}] is not available")
}

impl Exchange {
    pub(super) fn is_committed(&self) -> bool {
        self.committed || self.pending_error.is_some()
    }

    pub(super) fn dispatch_method(&self) -> &Method {
        if self
            .active_error
            .as_ref()
            .is_some_and(|error| !error.included)
        {
            &Method::GET
        } else {
            &self.method
        }
    }

    pub(super) fn send_error(&mut self, code: i32, message: Option<String>) -> i32 {
        if self.including() {
            return 1;
        }
        if self.is_committed() {
            return 0;
        }
        let Some(status) = u16::try_from(code)
            .ok()
            .and_then(|code| StatusCode::from_u16(code).ok())
        else {
            return abi::DISPATCH_NOT_FOUND;
        };
        self.status = status;
        self.body.clear();
        self.encoding.discard_buffer();
        self.headers.remove(header::CONTENT_LENGTH);
        self.pending_error = Some(Report {
            status,
            message: message.unwrap_or_default(),
            source: ReportSource::SendError,
        });
        1
    }

    pub(super) fn error_text(&self, attribute: &str) -> Option<&str> {
        let active = self.active_error.as_ref()?;
        match attribute {
            "message" => Some(&active.report.message),
            "request_uri" => Some(&active.uri),
            "query_string" => active.query.as_deref(),
            "servlet_name" => Some(&active.servlet),
            "method" => Some(self.method.as_str()),
            _ => None,
        }
    }

    pub(super) fn missing_error_page(&mut self) -> Option<StatusCode> {
        let active = self.active_error.as_mut()?;
        active.missing_page = true;
        Some(active.report.status)
    }

    fn end_error_dispatch(&mut self, succeeded: bool) {
        let Some(active) = self.active_error.take() else {
            return;
        };
        self.end_dispatch(succeeded);
        if active.included {
            // A failed exception page already owns the error report. Status
            // pages only take ownership when their include succeeds.
            self.committed_error_close = Some(succeeded || !active.exception_page);
            return;
        }
        if !succeeded && self.pending_error.is_none() {
            // An exception mapping owns the report even if the page fails
            // before writing. A status page can also have produced a body
            // that must survive the container's final error handling.
            let mut report = active.report;
            report.status = self.status;
            if active.exception_page || !self.body.is_empty() || self.status.as_u16() < 400 {
                report.source = ReportSource::FailedPage;
            }
            self.pending_error = Some(report);
        } else if let Some(pending) = &mut self.pending_error
            && !(succeeded && active.missing_page)
        {
            pending.source = ReportSource::Dispatch;
        } else {
            // A missing default error page has already used the custom error
            // dispatch. Do not replace its empty response with an HTML report.
            self.pending_error = None;
            self.committed = true;
            self.closed = true;
        }
    }

    pub(super) fn report_uncaught_exception(&mut self) {
        let report = self.pending_error.get_or_insert_with(|| Report {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: String::new(),
            source: ReportSource::Exception,
        });
        if matches!(report.source, ReportSource::SendError) {
            report.status = StatusCode::INTERNAL_SERVER_ERROR;
            report.source = ReportSource::Exception;
        }
    }

    pub(super) fn finish_committed_error(&mut self) {
        if self.version == Version::HTTP_2 {
            self.finish_http2_application_error();
        } else {
            let close = self.committed_error_close.unwrap_or(true);
            self.finish_response(!close);
            if close && let Some(connection) = &self.close_connection {
                connection.request();
            }
        }
    }

    pub(super) fn finish_error(&mut self) {
        let Some(error) = self.pending_error.take() else {
            return;
        };
        if self.committed {
            return;
        }
        self.status = error.status;
        self.committed = true;
        self.closed = true;
        if matches!(error.source, ReportSource::FailedPage)
            || (matches!(error.source, ReportSource::Exception) && !self.body.is_empty())
        {
            return;
        }
        self.headers.remove(header::CONTENT_LENGTH);
        self.headers.insert(
            header::CONTENT_TYPE,
            header::HeaderValue::from_static("text/html;charset=UTF-8"),
        );
        let title = error.status.canonical_reason().unwrap_or("Request failed");
        let detail = if error.message.is_empty() {
            title
        } else {
            &error.message
        };
        let mut page = format!(
            "<!doctype html><meta charset=\"UTF-8\"><title>{} ",
            error.status.as_u16()
        );
        escape_html(title, &mut page);
        page.push_str("</title><h1>");
        escape_html(title, &mut page);
        page.push_str("</h1><p>");
        escape_html(detail, &mut page);
        page.push_str("</p>");
        self.body = page.into_bytes();
    }
}

pub(super) fn escape_html(text: &str, output: &mut String) {
    for character in text.chars() {
        output.push_str(match character {
            '&' => "&amp;",
            '<' => "&lt;",
            '>' => "&gt;",
            '"' => "&quot;",
            '\'' => "&#39;",
            character => {
                output.push(character);
                continue;
            }
        });
    }
}

pub(super) fn link(linker: &mut Linker<Host>) -> wasmtime::Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::ServletSendError.name(),
        |mut caller: Caller<'_, Host>, token: i64, code: i32, message: Option<GuestArray>| {
            let message = message
                .map(|message| string(&mut caller, &message))
                .transpose()?;
            Ok(active(&mut caller, token).map_or(0, |exchange| exchange.send_error(code, message)))
        },
    )?;
    linker.func_wrap(abi::MODULE, Import::ServletErrorBegin.name(), begin)?;
    linker.func_wrap(
        abi::MODULE,
        Import::ServletErrorEnd.name(),
        |mut caller: Caller<'_, Host>, token: i64, succeeded: i32| {
            if let Some(exchange) = active(&mut caller, token) {
                exchange.end_error_dispatch(succeeded != 0);
            }
        },
    )?;
    Ok(())
}

fn begin(
    mut caller: Caller<'_, Host>,
    token: i64,
    location: Option<GuestArray>,
    message: Option<GuestArray>,
    exception: i32,
) -> wasmtime::Result<(i32, i32)> {
    let location = location
        .map(|location| string(&mut caller, &location))
        .transpose()?;
    let message = message
        .map(|message| string(&mut caller, &message))
        .transpose()?;
    let Some(exchange) = active(&mut caller, token) else {
        return Ok((abi::DISPATCH_INACTIVE, 0));
    };
    if exchange.active_error.is_some()
        || (exchange.committed
            && (exception != abi::SERVLET_ERROR_EXCEPTION_ALLOW_COMMITTED
                || exchange.async_cycle.is_some()))
    {
        return Ok((abi::DISPATCH_INACTIVE, 0));
    }
    let included = exchange.committed;
    let pending = exchange.pending_error.take();
    let report = if exception != 0 {
        let status = if included && location.is_none() {
            exchange.status
        } else {
            StatusCode::INTERNAL_SERVER_ERROR
        };
        let message = if location.is_some() {
            message
        } else {
            pending.map(|pending| pending.message)
        };
        Report {
            status,
            message: message.unwrap_or_default(),
            source: ReportSource::Exception,
        }
    } else if let Some(mut pending) = pending {
        pending.source = ReportSource::Dispatch;
        pending
    } else {
        return Ok((abi::DISPATCH_INACTIVE, 0));
    };
    let status = report.status.as_u16();
    let kind = if included {
        abi::DISPATCH_INCLUDE
    } else {
        abi::DISPATCH_ERROR
    };
    let routing = &caller.data().routing;
    let destination = location
        .as_deref()
        .or_else(|| routing.error_page(status))
        .and_then(|path| routing.destination(path, false, kind));
    let exchange = active(&mut caller, token).expect("active error response");
    let Some((servlet, target, filters)) = destination else {
        if !included {
            exchange.pending_error = Some(report);
        }
        return Ok((abi::DISPATCH_NOT_FOUND, i32::from(status)));
    };
    exchange.active_error = Some(Dispatch {
        report,
        included,
        exception_page: location.is_some(),
        missing_page: false,
        uri: exchange.view.uri.clone(),
        query: exchange.view.query.clone(),
        servlet: exchange.view.servlet.clone(),
    });
    if !included {
        exchange.status = StatusCode::from_u16(status).expect("valid error status");
        exchange.headers.remove(header::CONTENT_LENGTH);
        exchange.output = super::response_output::Mode::Unselected;
        exchange.closed = false;
    }
    exchange.begin_dispatch(kind, servlet, target, filters);
    exchange.async_allowed = false;
    Ok((servlet, i32::from(status)))
}
