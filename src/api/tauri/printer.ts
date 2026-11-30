import { invoke } from '@tauri-apps/api/core'
import {
  ENCODE,
  cut,
  feed,
  image,
  line,
  list_thermal_printers,
  print_thermal_printer,
  qr,
  table,
  text,
  title,
  type PrintJobRequest,
  type PrintSections,
  type PrinterInfo,
  type Text,
} from 'tauri-plugin-thermal-printer'
import { ToWords } from 'to-words'

type BackendResponse<T = unknown> = {
  success: boolean
  message: string
  response: T
}

type Callback = (response: BackendResponse<any>) => void
type Data = Record<string, any>

const amountToWords = new ToWords({
  localeCode: 'es-MX',
  converterOptions: {
    currency: true,
    ignoreDecimal: false,
    ignoreZeroCurrency: false,
    doNotAddOnly: false,
    currencyOptions: {
      name: 'Peso',
      plural: 'Pesos',
      symbol: '$',
      fractionalUnit: { name: 'Centavo', plural: 'Centavos', symbol: '¢' },
    },
  },
})

const deliver = (callback: unknown, response: BackendResponse) => {
  if (typeof callback === 'function') (callback as Callback)(response)
}

const failure = (message: string, error: unknown = null): BackendResponse => ({
  success: false,
  message,
  response: error == null ? null : String(error),
})

const value = (data: Data | null | undefined, key: string, fallback = ''): string => {
  const item = data?.[key]
  return item === null || item === undefined ? fallback : String(item)
}

const dateText = (raw: unknown): string => {
  if (raw === null || raw === undefined || raw === '') return ''
  const date = raw instanceof Date ? raw : new Date(String(raw))
  return Number.isNaN(date.getTime())
    ? String(raw)
    : new Intl.DateTimeFormat('es-MX', { dateStyle: 'short', timeStyle: 'short' }).format(date)
}

const cell = (content: unknown): Text => ({ text: content == null ? '' : String(content) })

const job = (printer: string, sections: PrintSections[]): PrintJobRequest => ({
  printer,
  paper_size: 'Mm80',
  options: { code_page: 0, encode: ENCODE.ACCENT_REMOVER, use_gbk: false },
  sections: [...sections, feed(4), cut()],
})

const printJob = async (
  printerName: string | null,
  sections: PrintSections[],
  callback: unknown,
  successMessage = 'Ticket impreso'
) => {
  if (!printerName) {
    deliver(callback, failure('Selecciona una impresora térmica. La generación de PDF aún no está migrada.'))
    return
  }
  try {
    await print_thermal_printer(job(printerName, sections))
    deliver(callback, { success: true, message: successMessage, response: null })
  } catch (error) {
    deliver(callback, failure('Error al imprimir el ticket', error))
  }
}

const listPrinters = async (): Promise<PrinterInfo[]> => list_thermal_printers()

const branchLogo = async (): Promise<PrintSections | null> => {
  try {
    const data = await invoke<string | null>('get_branch_logo_data')
    return data ? image(data, { max_width: 560, align: 'center', dithering: true }) : null
  } catch {
    return null
  }
}

export const tauriPrinterMethods = {
  getPrinters: async (callback: unknown) => {
    try {
      const printers = await listPrinters()
      const response = printers.map((printer) => ({
        name: printer.name,
        displayName: printer.name,
        description: printer.interface_type,
        status: printer.status,
        isDefault: false,
        statusText: printer.status === 'IDLE'
          ? 'Lista'
          : printer.status === 'BUSY'
            ? 'Imprimiendo'
            : printer.status || 'Desconocido',
        options: {},
      }))
      deliver(callback, { success: true, message: 'Impresoras obtenidas', response })
    } catch (error) {
      deliver(callback, failure('Error al obtener las impresoras', error))
    }
  },

  printTestTicket: async (printerName: string, callback: unknown) => {
    await printJob(printerName || null, [
      title('Mi Tienda POS', { align: 'center' }),
      text('Ticket de compra', { align: 'center' }),
      text(dateText(new Date()), { align: 'center' }),
      line('='),
      table(4, [[cell('1'), cell('Producto ejemplo'), cell('$100.00'), cell('$100.00')]], {
        column_widths: [4, 22, 10, 12],
        header: [cell('Cant.'), cell('Producto'), cell('Precio'), cell('Subtotal')],
        truncate: true,
      }),
      line('-'),
      text('Total: $100.00', { bold: true, align: 'right' }),
      line('-'),
      text('Gracias por su compra', { align: 'center' }),
      text('www.mitienda.com', { align: 'center' }),
    ], callback)
  },

  printSaleTicket: async (printerName: string | null, payload: Data, callback: unknown) => {
    const business = payload?.businessInfo || {}
    const ticket = payload?.ticketInfo || {}
    const payment = payload?.paymentInfo || {}
    const logo = printerName ? await branchLogo() : null
    const sections: PrintSections[] = [
      ...(logo ? [logo] : []),
      title(value(business, 'businessName').toLocaleUpperCase(), { align: 'center' }),
      text(value(business, 'legalName'), { align: 'center' }),
      text(value(business, 'address'), { align: 'center' }),
      text(value(business, 'location'), { align: 'center' }),
      text(`RFC: ${value(business, 'rfc')}`, { align: 'center' }),
      text('SUCURSAL', { bold: true, align: 'center' }),
      text(value(business, 'branchInfo').toLocaleUpperCase(), { align: 'center' }),
      line('='),
      text('Ticket de compra', { bold: true, align: 'center' }),
      text(`${value(ticket, 'ticketId')}   ${dateText(ticket.date)}`),
      text(`CAJA: ${value(ticket, 'cashier')}`),
      text(`Atendido por: ${value(ticket, 'attendedBy')}`),
      line('-'),
    ]

    const itemRows: Text[][] = []
    for (const item of payload?.items || []) {
      itemRows.push([
        cell(item.quantity),
        cell(item.name),
        cell(`$${item.price}`),
        cell(`$${item.subtotal}`),
      ])
      for (const discount of item.discounts || []) {
        itemRows.push([
          cell(''),
          cell(`- ${value(discount, 'description')}`),
          cell(''),
          cell(`-$${value(discount, 'amount')}`),
        ])
      }
    }
    sections.push(table(4, itemRows, {
      column_widths: [4, 22, 10, 12],
      header: [cell('Cant.'), cell('Producto'), cell('Precio'), cell('Subtotal')],
      truncate: true,
    }))
    sections.push(
      line('='),
      text(`Total: $${value(payment, 'total', '0.00')}`, { bold: true, align: 'right' }),
      text(`(${amountToWords.convert(Number(payment.total || 0))} ${String(payment.total || '0.00').split('.')[1]?.padEnd(2, '0') || '00'}/100 M.N.)`),
      text('(Precios con IVA incluido)'),
      text(`Impuestos: $${value(payment, 'tax', '0.00')}`),
      text(`Entregado: $${value(payment, 'amountGiven', '0.00')}`),
      text(`Cambio: $${value(payment, 'change', '0.00')}`),
      line('-'),
      text('Métodos de pago', { bold: true })
    )
    for (const method of payment.paymentMethods || []) {
      sections.push(text(`${value(method, 'name')}: $${value(method, 'amount')}`))
    }

    const customer = payload?.customerInfo
    if (customer) {
      sections.push(
        line('-'),
        text('CLIENTE', { bold: true, align: 'center' }),
        text(`Nombre: ${value(customer, 'name')}`),
        text(`Límite de crédito: $${value(customer, 'creditLimit')}`),
        text(`Saldo anterior: $${value(customer, 'previousBalance')}`),
        text(`Usado en esta compra: $${value(customer, 'currentPurchase')}`),
        text(`Saldo final: $${value(customer, 'finalBalance')}`),
        text(`Fecha límite pago: ${value(customer, 'paymentDueDate', 'N/A')}`),
        text(`Monto a pagar: $${value(customer, 'amountToPay')}`, { bold: true })
      )
    }

    if (payload?.invoiceInstructions || payload?.invoiceUrl || payload?.qrCode) {
      sections.push(
        line('-'),
        text('Facturación', { bold: true, align: 'center' }),
        text(value(payload, 'invoiceInstructions'), { align: 'center' }),
        text(value(payload, 'invoiceUrl'), { align: 'center' })
      )
      if (payload.invoiceUrl) sections.push(qr(String(payload.invoiceUrl), { align: 'center' }))
    }
    sections.push(
      line('-'),
      text(value(payload, 'thankYouMessage', 'Gracias por su compra'), { align: 'center' }),
      text(value(payload, 'businessUrl'), { align: 'center' })
    )
    await printJob(printerName, sections, callback)
  },

  printCloseCashRegisterTicket: async (printerName: string | null, payload: Data, callback: unknown) => {
    const business = payload?.businessInfo || {}
    const ticket = payload?.ticketInfo || {}
    let openedBy = value(ticket, 'openedBy')
    try {
      const sellers = await invoke<BackendResponse<Data[]>>('get_sellers')
      openedBy = sellers.response?.find((seller) => seller.id === openedBy)?.name || 'Anónimo'
    } catch {
      openedBy = 'Anónimo'
    }
    const logo = printerName ? await branchLogo() : null
    const sections: PrintSections[] = [
      ...(logo ? [logo] : []),
      title(value(business, 'businessName').toLocaleUpperCase(), { align: 'center' }),
      text(value(business, 'branchInfo').toLocaleUpperCase(), { align: 'center' }),
      text(`CAJA: ${value(business, 'posAlias')}`, { align: 'center' }),
      text(dateText(business.date), { align: 'center' }),
      line('='),
      text('Corte de caja', { bold: true, align: 'center' }),
      text(`Tipo: ${value(ticket, 'type') === 'full' ? 'Completo' : 'Parcial'}`),
      text(`Abierto por: ${openedBy}`),
      text(`Abierto a las: ${dateText(ticket.openedAt)}`),
      text(`Cerrado por: ${value(ticket, 'closedBy')}`),
      text(`Cerrado a las: ${dateText(ticket.closedAt)}`),
      line('-'),
    ]
    for (const item of payload?.items || []) {
      sections.push(text(`${value(item, 'name')}: ${value(item, 'symbol')}${value(item, 'value')}`))
    }
    if (payload?.totals?.length) {
      sections.push(line('='), text('Totales', { bold: true }))
      for (const total of payload.totals) {
        sections.push(text(`${value(total, 'name')}: ${value(total, 'symbol')}${value(total, 'value')}`, { bold: true }))
      }
    }
    sections.push(line('-'), text('Firma de quien realiza el corte'), feed(2))
    await printJob(printerName, sections, callback, 'Corte impreso')
  },

  printCloseCashRegisterReportTicket: (_payload: Data, callback: unknown) => {
    deliver(callback, failure('La exportación del reporte de corte a PDF aún no está migrada.'))
  },
}
