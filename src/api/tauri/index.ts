import { invoke } from '@tauri-apps/api/core'
import { tauriPrinterMethods } from './printer'
import { tauriPowerMethods } from './power'

type BridgeMethod = (...args: any[]) => any
type TauriBridge = Record<string, BridgeMethod>
type BackendResponse<T = unknown> = {
  success: boolean
  message: string
  response: T
}

const collectionMethods = new Set([
  'getActiveDiscounts',
  'getActiveProducts',
  'getAiModels',
  'getAllProducts',
  'getAllSellers',
  'getCashRegisterAudits',
  'getCategories',
  'getCustomers',
  'getDiscountProducts',
  'getDiscounts',
  'getPrinters',
  'getMovementsInTurn',
  'getPosSellers',
  'getProducts',
  'getProductsByCategory',
  'getPurchaseOrders',
  'getSales',
  'getSalesInTurn',
  'getSellers',
  'getTaxes',
  'getProviders',
])

const errorResponse = (method: string) => ({
  success: false,
  message: `La operación «${method}» todavía no está implementada en Tauri.`,
  response: collectionMethods.has(method) ? [] : null,
})

/** Invoca un comando Tauri ya migrado. Los métodos pendientes usan el stub inferior. */
export const invokeTauriCommand = <T>(
  command: string,
  args?: Record<string, unknown>
): Promise<T> => invoke<T>(command, args)

const invokeCallbackCommand = <T>(
  command: string,
  args: Record<string, unknown> | undefined,
  callback: unknown,
  failureMessage: string,
  fallback: T
): Promise<void> => {
  const deliver = typeof callback === 'function'
    ? callback as (response: BackendResponse<T>) => void
    : undefined

  return invokeTauriCommand<BackendResponse<T>>(command, args).then(
    (response) => {
      deliver?.(response)
    },
    (error: unknown) => {
      deliver?.({
        success: false,
        message: `${failureMessage}: ${String(error)}`,
        response: fallback,
      })
    }
  )
}

const migratedMethods: Record<string, BridgeMethod> = {
  ...tauriPrinterMethods,
  ...tauriPowerMethods,

  clearDatabase: (payload: unknown, callback: unknown) =>
    invokeCallbackCommand(
      'clear_database',
      { payload },
      callback,
      'Error al limpiar las tablas',
      null
    ),
  getVersion: (callback: unknown) => {
    const deliver = typeof callback === 'function'
      ? callback as (version: string) => void
      : undefined
    return invokeTauriCommand<string>('get_version').then((version) => {
      deliver?.(version)
    })
  },
  openExternalLink: (url: string) =>
    invokeTauriCommand<void>('open_external_link', { url }),

  // `getProducts` is the Electron bridge name used by the public getAllProducts wrapper.
  getProducts: (callback: unknown) =>
    invokeCallbackCommand('get_products', undefined, callback, 'Error al traer los productos', []),
  getActiveProducts: (callback: unknown) =>
    invokeCallbackCommand('get_active_products', undefined, callback, 'Error al traer los productos', []),
  getProductsByCategory: (categoryId: string, callback: unknown) =>
    invokeCallbackCommand(
      'get_products_by_category',
      { categoryId },
      callback,
      'Error al traer los productos',
      []
    ),
  createProduct: (product: unknown, callback: unknown) =>
    invokeCallbackCommand('create_product', { product }, callback, 'Error al crear el producto', null),
  updateProduct: (product: unknown, callback: unknown) =>
    invokeCallbackCommand('update_product', { product }, callback, 'Error al actualizar el producto', null),
  deleteProduct: (productId: string, callback: unknown) =>
    invokeCallbackCommand(
      'delete_product',
      { productId },
      callback,
      'Error al eliminar el producto',
      null
    ),

  getCategories: (callback: unknown) =>
    invokeCallbackCommand('get_categories', undefined, callback, 'Error al traer las categorias', []),
  createCategory: (category: unknown, callback: unknown) =>
    invokeCallbackCommand('create_category', { category }, callback, 'Error al crear la categoria', null),
  updateCategory: (category: unknown, callback: unknown) =>
    invokeCallbackCommand('update_category', { category }, callback, 'Error al actualizar la categoria', null),
  deleteCategory: (id: string, callback: unknown) =>
    invokeCallbackCommand('delete_category', { id }, callback, 'Error al eliminar la categoria', null),

  getTaxes: () => invokeTauriCommand<BackendResponse<unknown[]>>('get_taxes'),
  createTax: (data: unknown, callback: unknown) =>
    invokeCallbackCommand('create_tax', { data }, callback, 'Error al crear el impuesto', null),
  deleteTax: (id: string, callback: unknown) =>
    invokeCallbackCommand('delete_tax', { id }, callback, 'Error al eliminar el impuesto', null),

  getProviders: (callback: unknown) =>
    invokeCallbackCommand('get_providers', undefined, callback, 'Error al traer los proveedores', []),
  getProviderById: (id: string, callback: unknown) =>
    invokeCallbackCommand('get_provider_by_id', { id }, callback, 'Error al traer el proveedor', null),
  createProvider: (provider: unknown, callback: unknown) =>
    invokeCallbackCommand('create_provider', { provider }, callback, 'Error al crear el proveedor', null),
  updateProvider: (data: unknown, callback: unknown) =>
    invokeCallbackCommand('update_provider', { data }, callback, 'Error al actualizar el proveedor', null),
  deleteProvider: (id: string, callback: unknown) =>
    invokeCallbackCommand('delete_provider', { id }, callback, 'Error al eliminar el proveedor', null),

  getDiscounts: (callback: unknown) =>
    invokeCallbackCommand('get_discounts', undefined, callback, 'Error al traer los descuentos', []),
  getActiveDiscounts: () =>
    invokeTauriCommand<BackendResponse<unknown[]>>('get_active_discounts'),
  createDiscount: (discount: unknown, callback: unknown) =>
    invokeCallbackCommand('create_discount', { discount }, callback, 'Error al crear el descuento', null),
  updateDiscount: (discount: unknown, callback: unknown) =>
    invokeCallbackCommand('update_discount', { discount }, callback, 'Error al actualizar el descuento', null),
  deleteDiscount: (discountId: string, callback: unknown) =>
    invokeCallbackCommand('delete_discount', { discountId }, callback, 'Error al eliminar el descuento', null),
  getDiscountProducts: (discountId: string, callback: unknown) =>
    invokeCallbackCommand(
      'get_discount_products',
      { discountId },
      callback,
      'Error al traer los productos del descuento',
      []
    ),
  createDiscountProduct: (discountId: string, productsId: string[], callback: unknown) =>
    invokeCallbackCommand(
      'create_discount_product',
      { discountId, productsId },
      callback,
      'Error al asociar productos al descuento',
      null
    ),

  getCustomers: () => invokeTauriCommand<BackendResponse<unknown[]>>('get_customers'),
  createCustomer: (data: unknown, callback: unknown) =>
    invokeCallbackCommand('create_customer', { data }, callback, 'Error al crear el cliente', null),
  updateCustomer: (data: unknown, callback: unknown) =>
    invokeCallbackCommand('update_customer', { data }, callback, 'Error al actualizar el cliente', null),
  deleteCustomer: (customerId: string, callback: unknown) =>
    invokeCallbackCommand('delete_customer', { customerId }, callback, 'Error al eliminar el cliente', null),

  createSeller: (seller: unknown, callback: unknown) =>
    invokeCallbackCommand('create_seller', { seller }, callback, 'Error al crear el vendedor', null),
  updateSeller: (seller: unknown, callback: unknown) =>
    invokeCallbackCommand('update_seller', { seller }, callback, 'Error al actualizar el vendedor', null),
  updatePermissionsSeller: (params: unknown, callback: unknown) =>
    invokeCallbackCommand(
      'update_permissions_seller',
      { params },
      callback,
      'Error al actualizar los permisos',
      null
    ),
  deleteSellerById: (sellerId: string, callback: unknown) =>
    invokeCallbackCommand(
      'delete_seller_by_id',
      { sellerId },
      callback,
      'Error al eliminar el vendedor',
      null
    ),
  startSession: (params: unknown, callback: unknown) =>
    invokeCallbackCommand('start_session', { params }, callback, 'Error al iniciar sesión', null),
  closeSession: (sellerId: string) =>
    invokeTauriCommand<BackendResponse<unknown>>('close_session', { sellerId }),
  getSellers: (callback: unknown) =>
    invokeCallbackCommand('get_sellers', undefined, callback, 'Error al traer los vendedores', []),
  getAllSellers: (callback: unknown) =>
    invokeCallbackCommand(
      'get_all_sellers',
      undefined,
      callback,
      'Error al traer los vendedores',
      []
    ),
  getPosSellers: (callback: unknown) =>
    invokeCallbackCommand(
      'get_pos_sellers',
      undefined,
      callback,
      'Error al obtener los vendedores del POS',
      []
    ),

  createSale: (payload: unknown, callback: unknown) =>
    invokeCallbackCommand('create_sale', { payload }, callback, 'Error al crear la venta', null),
  getSales: (callback: unknown) =>
    invokeCallbackCommand('get_sales', undefined, callback, 'Error al traer las ventas', []),
  getSalesInTurn: (idCashRegister: string, callback: unknown) =>
    invokeCallbackCommand(
      'get_sales_in_turn',
      { idCashRegister },
      callback,
      'Error al traer las ventas',
      []
    ),
  generateSaleFolio: () =>
    invokeTauriCommand<BackendResponse<unknown>>('generate_sale_folio'),

  getCashRegisterActive: () =>
    invokeTauriCommand<BackendResponse<unknown>>('get_cash_register_active'),
  getCurrentCashRegisterState: () =>
    invokeTauriCommand<BackendResponse<unknown>>('get_current_cash_register_state'),
  createCashRegister: (data: unknown, callback: unknown) =>
    invokeCallbackCommand(
      'create_cash_register',
      { data },
      callback,
      'Error al crear la caja registradora',
      null
    ),
  createCashRegisterAudit: (data: unknown, callback: unknown) =>
    invokeCallbackCommand(
      'create_cash_register_audit',
      { data },
      callback,
      'Error al registrar el cierre de caja',
      null
    ),
  getCashRegisterAudits: () =>
    invokeTauriCommand<BackendResponse<unknown[]>>('get_cash_register_audits'),
  createCashMovement: (data: unknown, callback: unknown) =>
    invokeCallbackCommand(
      'create_cash_movement',
      { data },
      callback,
      'Error al crear el movimiento de caja',
      null
    ),
  getMovementsInTurn: (cashRegisterId: string, callback: unknown) =>
    invokeCallbackCommand(
      'get_movements_in_turn',
      { cashRegisterId },
      callback,
      'Error al obtener los movimientos de caja',
      []
    ),

  getAiModels: (callback: unknown) =>
    invokeCallbackCommand('get_ai_models', undefined, callback, 'Error al obtener los modelos de IA', []),
  getAiModelById: (id: string, callback: unknown) =>
    invokeCallbackCommand('get_ai_model_by_id', { id }, callback, 'Error al obtener el modelo de IA', null),
  createAiModel: (aiModel: unknown, callback: unknown) =>
    invokeCallbackCommand('create_ai_model', { aiModel }, callback, 'Error al crear el modelo de IA', null),
  updateAiModel: (payload: unknown, callback: unknown) =>
    invokeCallbackCommand('update_ai_model', { payload }, callback, 'Error al actualizar el modelo de IA', null),
  deleteAiModel: (id: string, callback: unknown) =>
    invokeCallbackCommand('delete_ai_model', { id }, callback, 'Error al eliminar el modelo de IA', null),
  updateAiModelStatus: (payload: unknown, callback: unknown) =>
    invokeCallbackCommand('update_ai_model_status', { payload }, callback, 'Error al actualizar el estado del modelo de IA', null),
  setDefaultAiModel: (payload: unknown, callback: unknown) =>
    invokeCallbackCommand('set_default_ai_model', { payload }, callback, 'Error al establecer el modelo predeterminado', null),

  getPurchaseOrders: (callback: unknown) =>
    invokeCallbackCommand('get_purchase_orders', undefined, callback, 'Error al obtener las órdenes de compra', []),
  createPurchaseOrder: (payload: unknown, callback: unknown) =>
    invokeCallbackCommand('create_purchase_order', { payload }, callback, 'Error al crear la orden de compra', null),
  updatePurchaseOrder: (payload: unknown, callback: unknown) =>
    invokeCallbackCommand('update_purchase_order', { payload }, callback, 'Error al actualizar la orden de compra', null),
  updatePurchaseOrderItem: (payload: unknown, callback: unknown) =>
    invokeCallbackCommand('update_purchase_order_item', { payload }, callback, 'Error al actualizar el item de la orden', null),
  updatePurchaseOrderItems: (items: unknown, callback: unknown) =>
    invokeCallbackCommand('update_purchase_order_items', { items }, callback, 'Error al actualizar los items', null),
  updatePurchaseOrderStatus: (payload: unknown, callback: unknown) =>
    invokeCallbackCommand('update_purchase_order_status', { payload }, callback, 'Error al actualizar el estado de la orden', null),
  updatePurchaseOrderDraftItems: (params: unknown, callback: unknown) =>
    invokeCallbackCommand('update_purchase_order_draft_items', { params }, callback, 'Error al actualizar los items del borrador', null),
  deletePurchaseOrder: (id: string, callback: unknown) =>
    invokeCallbackCommand('delete_purchase_order', { id }, callback, 'Error al eliminar la orden de compra', null),

  getCompany: (callback: unknown) =>
    invokeCallbackCommand('get_company', undefined, callback, 'Error al obtener la empresa', null),
  getPosCompany: (callback: unknown) =>
    invokeCallbackCommand('get_pos_company', undefined, callback, 'Error al obtener la empresa del POS', null),
  getBranchInfo: (callback: unknown) =>
    invokeCallbackCommand('get_branch_info', undefined, callback, 'Error al traer la sucursal', null),
  setBranchLogo: (setDefaultLogo: boolean, callback: unknown) =>
    invokeCallbackCommand(
      'set_branch_logo',
      { setDefaultLogo },
      callback,
      'Error al actualizar el logo de la sucursal',
      null
    ),
  getBranchesByEmail: (email: string, callback: unknown) =>
    invokeCallbackCommand('get_branches_by_email', { email }, callback, 'Error al traer las sucursales', []),

  initialConfiguration: (payload: unknown, callback: unknown) =>
    invokeCallbackCommand('initial_configuration', { payload }, callback, 'Error en la configuración inicial', null),
  getConfiguration: (callback: unknown) =>
    invokeCallbackCommand('get_configuration', undefined, callback, 'Error al traer la configuración', null),
  setDefaultPrinter: (printerName: string | null, callback: unknown) =>
    invokeCallbackCommand('set_default_printer', { printerName }, callback, 'Error al actualizar la impresora por defecto', null),
  createConfiguration: (configuration: unknown, callback: unknown) =>
    invokeCallbackCommand('create_configuration', { configuration }, callback, 'Error al guardar la configuración', null),
  updateConfiguration: (configuration: unknown, callback: unknown) =>
    invokeCallbackCommand('update_configuration', { configuration }, callback, 'Error al actualizar la configuración', null),
}

const createStub = (method: string): BridgeMethod => (...args: unknown[]) => {
  if (method === 'closeApp' || method === 'restartApp') return undefined

  const callback = args
    .slice()
    .reverse()
    .find((argument) => typeof argument === 'function') as
    | ((value: unknown) => void)
    | undefined

  const result = method === 'getVersion' ? 'Tauri PoC' : errorResponse(method)

  console.warn(`[tauri] ${result === 'Tauri PoC' ? 'getVersion' : method}: backend pendiente`)

  if (callback) {
    queueMicrotask(() => callback(result))
    return undefined
  }

  return result
}

export const createTauriBackend = (): TauriBridge =>
  new Proxy({} as TauriBridge, {
    get: (_target, property) => {
      if (typeof property !== 'string') return undefined
      if (property in migratedMethods) return migratedMethods[property]
      return createStub(property)
    },
  })
